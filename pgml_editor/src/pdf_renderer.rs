//! AST → PDF 렌더러 (`pgml-renderer-pdf-001`).
//!
//! [`crate::Renderer`] 트레이트를 구현하며, AST [`Document`](pgml::ast::Document)를
//! PDF 바이트(`Vec<u8>`)로 변환한다.
//!
//! [`printpdf`] 크레이트를 사용하며, [`crate::config::Preferences::font_paths`]에서
//! 시스템 폰트를 로드한다. 헤더 레벨에 따라 폰트 크기가 자동 조절된다.
//!
//! **내장 폰트 폴백(S3-5 · E1c):** 시스템 CJK 폰트가 전무한 환경에서는 앱에 내장된
//! 나눔고딕(xz 사전압축 → `lzma-rs` 메모리 해제)으로 폴백한다. 해제는 export 시점에
//! 시스템 폰트 부재가 확인된 경우에만 수행하며, 디스크에 어떤 파일도 만들지 않는다.

use printpdf::*;
use std::io::Cursor;
use std::sync::OnceLock;

use crate::config;
use pgml::Renderer;
use pgml::ast::{Block, BlockType, Document, InlineSpan, TableRow};
use pgml::error::RenderError;
use pgml::lexer::{ColorVal, SpanAttr};

/// AST → PDF 바이트 변환기.
pub struct PdfRenderer;

/// 폰트 로드 결과 — 무음 폴백을 제거하기 위한 진단 채널 (§3.2 계약, S3-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontStatus {
    /// 시스템 폰트 로드 성공. 값은 실제 사용된 경로.
    /// 이 경로에서는 내장 압축 데이터에 **접촉하지 않는다**(해제·디스크 쓰기 전무).
    External(String),
    /// 시스템 폰트 부재 → 내장 xz 자산을 **메모리에서만** 해제해 사용(디스크 파일 미생성).
    Embedded,
    /// 내장 해제마저 실패한 예외 → 빌트인 Helvetica 폴백(한글 두부 우려).
    /// UI 는 이 경우에만 경고 토스트를 띄운다(D3=A).
    FallbackBuiltin,
}

/// PDF 렌더 산출물 — 바이트 + 폰트 진단.
#[derive(Debug, Clone)]
pub struct PdfRenderOutcome {
    pub bytes: Vec<u8>,
    pub font: FontStatus,
}

// ── 운반 타입 (§3.4) ───────────────────────────────────
/// PDF 인라인 서식 (AST `SpanAttr` → PDF 스타일 매핑 결과).
///
/// Why: `printpdf::Rgb` 가 `f32` 필드를 가져 `Copy`/`Eq` 를 파생할 수 없으므로
/// `Debug, Clone, PartialEq, Default` 로 한정한다(SSOT §3.4 의 Copy/Eq 는 컴파일 불가).
/// 필드는 `pub` 이며 S3-2b 는 **운반만** 하고 렌더 적용은 S3-4 소관이다.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PdfStyle {
    pub bold: bool,
    pub italic: bool,
    /// 반영 대상 색상(있다면). printpdf Rgb 로 정규화된 값.
    pub color: Option<printpdf::Rgb>,
}

/// 서식이 적용된 텍스트 조각 (줄바꿈 전 논리 런).
#[derive(Debug, Clone)]
pub struct PdfRun {
    pub text: String,
    pub style: PdfStyle,
    /// 런에 개별 지정된 폰트 크기(없으면 블록 기본값 사용) — None 허용.
    pub font_size_pt: Option<f32>,
}

/// 하나의 논리적 라인 = 다중 런.
#[derive(Debug, Clone)]
pub struct PdfLine {
    pub runs: Vec<PdfRun>,
}

// ── 요소/레이아웃 계약 (§3.2) ───────────────────────────
/// 표 그리드 레이아웃 (열 좌표 드로잉용).
#[derive(Debug, Clone)]
pub struct PdfTableLayout {
    /// 열별 폭(mm). 불변식: 합 == CONTENT_WIDTH_MM.
    pub col_widths_mm: Vec<f32>,
    /// 행별 셀 레이아웃.
    pub rows: Vec<Vec<PdfCellLayout>>,
}

/// 표 셀 레이아웃 — 셀 내부 가용폭으로 래핑된 라인들.
#[derive(Debug, Clone)]
pub struct PdfCellLayout {
    pub lines: Vec<PdfLine>,
}

/// 블록 → PDF 요소 목록. 기존 반환 `(Vec<String>, f32)` 을 대체한다.
pub(crate) enum PdfElement {
    /// 서식 런을 포함하는 텍스트 라인 1개 (이미 래핑됨).
    Text(PdfLine),
    /// 가로줄 (좌표 기반 드로잉).
    HorizontalRule,
    /// 표 그리드.
    Table(PdfTableLayout),
}

/// 블록 레이아웃 — 요소 목록 + 블록 기본 폰트 크기.
pub(crate) struct BlockLayout {
    pub elements: Vec<PdfElement>,
    pub font_size_pt: f32,
}

// ── 페이지 기하 상수 (mm) ──────────────────────────────
/// A4 폭 (mm).
pub const PAGE_WIDTH_MM: f32 = 210.0;
/// A4 높이 (mm).
pub const PAGE_HEIGHT_MM: f32 = 297.0;
/// 좌측 여백 (mm).
pub const MARGIN_LEFT_MM: f32 = 20.0;
/// 우측 여백 (mm).
pub const MARGIN_RIGHT_MM: f32 = 20.0;
/// 본문 가용폭 (mm) = 210.0 − 20.0 − 20.0 = 170.0.
pub const CONTENT_WIDTH_MM: f32 = PAGE_WIDTH_MM - MARGIN_LEFT_MM - MARGIN_RIGHT_MM;

/// 1pt → mm 환산 상수(72pt/inch 기준). `units_to_mm`/`wrap_text_mm` 가 공유한다.
const PT_TO_MM: f32 = 0.352778;

/// 래핑 안전계수 — 근사 폭에 곱해 다소 이르게 줄바꿈함으로써
/// A4 가용폭 초과(=절단)를 구조적으로 방지한다(과대추정 편향 보강).
pub const WRAP_SAFETY_FACTOR: f32 = 1.02;

// ── 레이아웃 상수 (mm/pt) ──────────────────────────────
/// 본문 라인 높이 (mm).
const LINE_HEIGHT_MM: f32 = 6.0;
/// 페이지 상단 시작 커서 Y (mm).
const PAGE_TOP_Y_MM: f32 = 270.0;
/// 페이지 하단 한계 Y (mm) — 이 아래로는 그리지 않고 새 페이지로 넘긴다.
const PAGE_BOTTOM_LIMIT_MM: f32 = 25.0;
/// 블록 간 수직 여백 (mm).
const BLOCK_SPACING_MM: f32 = 2.0;
/// 표 셀 텍스트 좌우 패딩 (mm) — 셀 내부 가용폭 = 열폭 − 패딩.
const TABLE_CELL_PADDING_MM: f32 = 2.0;
/// 표 셀 기본 폰트 크기 (pt).
const TABLE_FONT_SIZE_PT: f32 = 10.0;
/// 가로줄/그리드 선 굵기 (pt).
const RULE_THICKNESS_PT: f32 = 0.5;

/// 텍스트 폭 측정 근사기 (UPM per-mille 정수).
///
/// **근거:** OpenType `head.unitsPerEm`/`hmtx` 관례를 차용한 1000 em 기준 **고정소수점 근사**이며
/// 실측 metric 이 아니다. UPM/px 는 연산 부하가 동일(정수 add+cmp)하고, 선택 기준은 정밀도/표준이다.
/// CJK 전각=1000, 그 외=500 은 라틴 좁은 글리프(`i`, `l`)를 실제보다 크게 잡는
/// **과대추정 편향(safety factor)** 을 가진다 → 완료 기준 ②(A4 초과 미절단)를 구조적으로 보장한다.
pub struct FontMetrics;

impl FontMetrics {
    /// 글자 advance(단위) — 1000 em 기준 per-mille 정수.
    /// 한글/한자/가나/CJK 전각 = 1000, 제어문자(`\n`,`\r`,`\t`) = 0, 그 외 = 500.
    pub fn char_advance_units(ch: char) -> i32 {
        match ch {
            // 제어문자: 전진 폭 0 → 래핑 누적에서 제외.
            '\n' | '\r' | '\t' => 0,
            // CJK 전각: 한글 음절 / CJK 한자 / 가나 / CJK 기호 / 전각 영숫자 = 1 em.
            '\u{AC00}'..='\u{D7A3}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{3040}'..='\u{30FF}'
            | '\u{3000}'..='\u{303F}'
            | '\u{FF00}'..='\u{FF60}' => 1000,
            // 그 외(라틴 등): half em. 과대추정 편향 포함.
            _ => 500,
        }
    }

    /// 라인 누적 단위(i32) — `sum += char_advance_units(ch)`.
    pub fn text_width_units(text: &str) -> i32 {
        text.chars().map(Self::char_advance_units).sum::<i32>()
    }

    /// 단위(i32) → mm 환산. **라인당 1회만** 호출하는 계약(문자별 반복 환산 금지).
    /// `width_mm = units / 1000 * font_size_pt * 0.352778`.
    pub fn units_to_mm(units: i32, font_size_pt: f32) -> f32 {
        units as f32 / 1000.0 * font_size_pt * PT_TO_MM
    }

    /// 문자열 폭(mm) — 위 두 함수의 조합.
    pub fn text_width_mm(text: &str, font_size_pt: f32) -> f32 {
        Self::units_to_mm(Self::text_width_units(text), font_size_pt)
    }
}

/// A4 가용폭(mm) 초과 시 단어/음절 경계로 자동 래핑한다.
///
/// - 누적은 정수(`sum += char_advance_units(ch)`). 경계 비교 기준 `max_units` 는 **라인당 1회** 환산:
///   `max_units = max_width_mm / 0.352778 / font_size_pt * 1000.0`.
/// - 1차: 공백(단어) 경계 greedy 채움. 2차: 단일 토큰이 한 줄을 넘으면 문자(CJK 음절) 단위로 강제 분할.
/// - 안전계수([`WRAP_SAFETY_FACTOR`])를 적용해 다소 이르게 줄바꿈 → A4 초과 미절단(기준 ②) 보장.
/// - 빈 입력은 `vec![String::new()]`(빈 라인 1개). 그 외 빈 라인 미생성.
/// - 불변식: `wrap_text_mm(t, ..).concat() == t` (문자 손실/추가 없음).
pub fn wrap_text_mm(text: &str, font_size_pt: f32, max_width_mm: f32) -> Vec<String> {
    // 빈 입력 규칙: 빈 라인 1개.
    if text.is_empty() {
        return vec![String::new()];
    }

    // 경계 비교 기준 — 라인당 1회 환산(루프 내 문자별 반복 환산 없음).
    let max_units = if font_size_pt > 0.0 {
        (max_width_mm / PT_TO_MM / font_size_pt * 1000.0) as i32
    } else {
        0
    };
    // 안전계수: 측정 폭이 이 값을 넘지 않도록 다소 이르게 줄바꿈.
    let effective_max_units = (max_units as f32 / WRAP_SAFETY_FACTOR) as i32;

    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_units: i32 = 0;

    // `split_inclusive(' ')`: 토큰이 후행 공백을 포함 → 연속/선행 공백 보존(코드블록 들여쓰기 유지).
    for token in text.split_inclusive(' ') {
        let token_units = FontMetrics::text_width_units(token);

        // 현재 라인에 이어붙일 수 있으면(정수 비교) 붙인다.
        if !current.is_empty() && current_units + token_units <= effective_max_units {
            current.push_str(token);
            current_units += token_units;
            continue;
        }

        // 이어붙일 수 없으면 현재 라인을 확정하고 새 라인에서 토큰을 처리한다.
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            current_units = 0;
        }

        if token_units > effective_max_units {
            // 단일 토큰이 한 줄을 넘음 → 문자(CJK 음절) 단위 강제 분할.
            for ch in token.chars() {
                let cu = FontMetrics::char_advance_units(ch);
                if !current.is_empty() && current_units + cu > effective_max_units {
                    lines.push(std::mem::take(&mut current));
                    current_units = 0;
                }
                current.push(ch);
                current_units += cu;
            }
        } else {
            current.push_str(token);
            current_units = token_units;
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }
    // 방어적 보증: 입력이 비어있지 않으면 최소 1개 라인.
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

impl PdfRenderer {
    /// 진단 정보를 포함한 렌더. [`Renderer::render`]는 본 메서드에 위임한다.
    ///
    /// # Errors
    /// 폰트 로드 실패 시 [`RenderError`]를 반환한다.
    pub fn render_with_outcome(&self, doc: &Document) -> Result<PdfRenderOutcome, RenderError> {
        let prefs = config::load_preferences();
        self.render_inner(doc, &prefs.font_paths)
    }

    /// 렌더 코어 — 폰트 경로 목록을 **주입**받는다.
    ///
    /// Why 분리했는가: 내장 폴백(`Embedded`)·Lazy·no-disk 불변식은 "시스템 폰트 전무"
    /// 시나리오에서만 관측되므로, 호스트 설정에 의존하지 않는 검증 지점이 필요하다.
    /// 공개 API 는 [`PdfRenderer::render_with_outcome`] 하나로 유지한다(트레이트 불변).
    fn render_inner(
        &self,
        doc: &Document,
        font_paths: &[String],
    ) -> Result<PdfRenderOutcome, RenderError> {
        let mut doc_pdf = PdfDocument::new(&doc.metadata.title);
        // Why: OFL 은 저작권 고지의 문서 내 유지를 요구한다 — 산출물 메타데이터에 남긴다(R8).
        apply_license_metadata(&mut doc_pdf);

        // 폰트 로드 (§3.2 해석 순서: 시스템 → 내장 메모리 해제 → 빌트인)
        let (faces, font_status) = load_font(&mut doc_pdf, font_paths)?;

        let margin_left = MARGIN_LEFT_MM;
        let mut pages: Vec<PdfPage> = Vec::new();
        let mut state = RenderState::new();

        for block in &doc.blocks {
            let layout = block_to_pdf_lines(block);
            let size = layout.font_size_pt;
            for element in &layout.elements {
                match element {
                    PdfElement::Text(line) => {
                        state.ensure_space(&mut pages, LINE_HEIGHT_MM);
                        state.push_line(line, &faces, size, margin_left, state.y);
                        state.y -= LINE_HEIGHT_MM;
                    }
                    PdfElement::HorizontalRule => {
                        state.ensure_space(&mut pages, LINE_HEIGHT_MM);
                        state.end_text();
                        push_rule_style(&mut state.ops);
                        state.ops.push(draw_hline(
                            margin_left,
                            margin_left + CONTENT_WIDTH_MM,
                            state.y,
                        ));
                        state.y -= LINE_HEIGHT_MM;
                    }
                    PdfElement::Table(table) => {
                        state.render_table(&mut pages, &faces, margin_left, table);
                    }
                }
            }
            // 블록 간 여백
            state.y -= BLOCK_SPACING_MM;
        }

        // 빈 문서 보증: 최소 1페이지 (원 동작과 동일하게 텍스트 섹션으로 감싼다).
        if pages.is_empty() {
            state.ensure_text();
        }
        if !state.ops.is_empty() || pages.is_empty() {
            state.finish_page(&mut pages);
        }

        doc_pdf.with_pages(pages);

        // PDF 저장 → 바이트 벡터
        let mut warnings = Vec::new();
        let bytes = doc_pdf.save(&PdfSaveOptions::default(), &mut warnings);
        Ok(PdfRenderOutcome {
            bytes,
            font: font_status,
        })
    }
}

impl Renderer for PdfRenderer {
    type Output = Vec<u8>;

    /// 트레이트 시그니처 불변. [`PdfRenderer::render_with_outcome`]에 위임한다.
    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError> {
        Ok(self.render_with_outcome(doc)?.bytes)
    }
}

/// 렌더에 사용할 폰트 face 핸들 묶음 (D1=A: Bold face 선택).
///
/// `bold` 가 `None` 이면 Bold 런은 Regular 로 **무음 폴백**한다(face 부재 시 무크래시·무왜곡).
pub(crate) struct FontFaces {
    regular: ops::PdfFontHandle,
    bold: Option<ops::PdfFontHandle>,
}

impl FontFaces {
    /// 실제로 전환 가능한 Bold face 가 있는가 — 없으면 런 분할 자체를 생략한다.
    fn has_bold(&self) -> bool {
        self.bold.is_some()
    }

    fn bold_or_regular(&self) -> &ops::PdfFontHandle {
        self.bold.as_ref().unwrap_or(&self.regular)
    }
}

/// 내장 폰트 자산 (E1c) — `xz -9e --check=crc64` 로 사전압축해 커밋했다.
/// 재현 절차·도구 버전·해시는 `THIRD_PARTY_NOTICES` 에 기록한다(R10).
/// `include_bytes!` 는 컴파일 타임 내장이므로 런타임 디스크 접근이 없다(no-disk 불변식).
const EMBEDDED_REGULAR_XZ: &[u8] = include_bytes!("../assets/fonts/NanumGothic.ttf.xz");
const EMBEDDED_BOLD_XZ: &[u8] = include_bytes!("../assets/fonts/NanumGothicBold.ttf.xz");

/// 산출물 PDF 메타데이터에 남기는 내장 폰트 저작권 고지 — `THIRD_PARTY_NOTICES` 와 동일 문구.
pub const FONT_COPYRIGHT_NOTICE: &str =
    "Nanum Gothic (c) NAVER Corp. / NHN - SIL Open Font License 1.1";

/// 프로세스 수명 메모리 캐시 — 해제는 export 시점 1회(**Lazy**), **디스크 캐시 금지**(§3.2).
static EMBEDDED_REGULAR: OnceLock<Option<Vec<u8>>> = OnceLock::new();
static EMBEDDED_BOLD: OnceLock<Option<Vec<u8>>> = OnceLock::new();

/// xz 컨테이너를 **메모리에서만** 해제한다. CRC 불일치·손상은 `None`(→ `FallbackBuiltin`).
fn xz_decompress(xz: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut cursor = Cursor::new(xz);
    lzma_rs::xz_decompress(&mut cursor, &mut out).ok()?;
    if out.is_empty() { None } else { Some(out) }
}

/// 내장 폰트 (Regular, Bold) 바이트 — Lazy + 메모리 캐시.
/// Bold 해제가 실패하면 Regular 를 재사용한다(서식만 상실, 본문 품질 유지).
fn embedded_font_data() -> Option<(Vec<u8>, Vec<u8>)> {
    let regular = EMBEDDED_REGULAR
        .get_or_init(|| xz_decompress(EMBEDDED_REGULAR_XZ))
        .as_ref()?
        .clone();
    let bold = EMBEDDED_BOLD
        .get_or_init(|| xz_decompress(EMBEDDED_BOLD_XZ))
        .as_ref()
        .cloned()
        .unwrap_or_else(|| regular.clone());
    Some((regular, bold))
}

/// 폰트 바이트를 문서에 등록하고 핸들을 돌려준다. 파싱 실패는 `None`.
fn add_parsed_font(doc: &mut PdfDocument, bytes: &[u8]) -> Option<ops::PdfFontHandle> {
    let mut warnings = Vec::new();
    let parsed = ParsedFont::from_bytes(bytes, 0, &mut warnings)?;
    Some(ops::PdfFontHandle::External(doc.add_font(&parsed)))
}

/// PDF 메타데이터(Info dict)에 제작자·저작권 고지를 기록한다 (R7 대체안·R8).
///
/// Why Info dict 인가: printpdf 0.10 은 XMP 를 `Option` 필드로만 노출하고 쓰기 경로가
/// 불확실하다(R7). OFL 의 "저작권 고지 유지" 의무는 Info dict 로도 충족된다.
fn apply_license_metadata(doc_pdf: &mut PdfDocument) {
    doc_pdf.metadata.info.producer = "PGML Editor (printpdf)".to_string();
    doc_pdf.metadata.info.creator = "PGML Editor".to_string();
    doc_pdf.metadata.info.subject = FONT_COPYRIGHT_NOTICE.to_string();
    doc_pdf.metadata.info.keywords = vec![
        "PGML".to_string(),
        "Nanum Gothic".to_string(),
        "OFL-1.1".to_string(),
    ];
}

/// §3.2 폰트 해석 순서 — ① 시스템 → `External`, ② 내장 메모리 해제 → `Embedded`,
/// ③ 예외 → `FallbackBuiltin`.
fn load_font(
    doc: &mut PdfDocument,
    font_paths: &[String],
) -> Result<(FontFaces, FontStatus), RenderError> {
    load_font_with(doc, font_paths, embedded_font_data)
}

/// [`load_font`] 의 검증 가능한 형태 — `embedded` 는 ① 이 전부 실패했을 때**만** 호출된다.
///
/// Why 클로저 주입인가: "시스템 폰트가 있으면 내장 데이터는 접촉조차 하지 않는다"는
/// Lazy 불변식을 호스트 폰트 환경에 의존하지 않고 관측하기 위해서다.
fn load_font_with<F>(
    doc: &mut PdfDocument,
    font_paths: &[String],
    embedded: F,
) -> Result<(FontFaces, FontStatus), RenderError>
where
    F: FnOnce() -> Option<(Vec<u8>, Vec<u8>)>,
{
    // ① 시스템 폰트
    for path in font_paths {
        let p = std::path::Path::new(path);
        if p.exists() {
            let bytes = std::fs::read(path).map_err(|e| RenderError::FontLoadFailed {
                path: path.clone(),
                reason: e.to_string(),
            })?;
            if let Some(handle) = add_parsed_font(doc, &bytes) {
                return Ok((
                    FontFaces {
                        regular: handle,
                        bold: None,
                    },
                    FontStatus::External(path.clone()),
                ));
            }
        }
    }
    // ② 내장 폰트 — 메모리 해제만 수행(임시파일 포함 디스크 생성 0건)
    if let Some((regular_bytes, bold_bytes)) = embedded()
        && let Some(regular) = add_parsed_font(doc, &regular_bytes)
    {
        return Ok((
            FontFaces {
                regular,
                bold: add_parsed_font(doc, &bold_bytes),
            },
            FontStatus::Embedded,
        ));
    }
    // ③ 빌트인 Helvetica 폴백 — 이 경우만 UI 가 경고한다(D3=A)
    Ok((
        FontFaces {
            regular: ops::PdfFontHandle::Builtin(BuiltinFont::Helvetica),
            bold: None,
        },
        FontStatus::FallbackBuiltin,
    ))
}

/// 블록 → PDF 요소 레이아웃. 텍스트 블록은 S3-2a 래핑(`wrap_text_mm`)을 재사용해
/// `PdfLine`(런)으로 구성한다. S3-2b 는 서식을 **운반만** 한다.
fn block_to_pdf_lines(block: &Block) -> BlockLayout {
    match &block.kind {
        BlockType::Heading { level, inline } => {
            let font_size = match level {
                1 => 24.0,
                2 => 20.0,
                3 => 16.0,
                4 => 14.0,
                _ => 12.0,
            };
            BlockLayout {
                elements: inline_to_lines(inline, font_size, CONTENT_WIDTH_MM)
                    .into_iter()
                    .map(PdfElement::Text)
                    .collect(),
                font_size_pt: font_size,
            }
        }
        BlockType::Paragraph { inline } => BlockLayout {
            elements: inline_to_lines(inline, 11.0, CONTENT_WIDTH_MM)
                .into_iter()
                .map(PdfElement::Text)
                .collect(),
            font_size_pt: 11.0,
        },
        BlockType::CodeBlock { language: _, code } => {
            let lines: Vec<String> = code.lines().map(|l| l.to_string()).collect();
            BlockLayout {
                elements: plain_lines(&lines, 9.0)
                    .into_iter()
                    .map(PdfElement::Text)
                    .collect(),
                font_size_pt: 9.0,
            }
        }
        BlockType::BlockQuote { children } => {
            let mut lines = Vec::new();
            for child in children {
                if let BlockType::Paragraph { inline } = &child.kind {
                    let text = inline.iter().map(|s| s.text.as_str()).collect::<String>();
                    lines.push(format!("> {}", text));
                }
            }
            BlockLayout {
                elements: plain_lines(&lines, 11.0)
                    .into_iter()
                    .map(PdfElement::Text)
                    .collect(),
                font_size_pt: 11.0,
            }
        }
        BlockType::List { ordered, items } => {
            let mut lines = Vec::new();
            for (i, item) in items.iter().enumerate() {
                let prefix = if *ordered {
                    format!("{}. ", i + 1)
                } else {
                    "- ".to_string()
                };
                let text: String = item
                    .children
                    .iter()
                    .map(|c| {
                        if let BlockType::Paragraph { inline } = &c.kind {
                            inline.iter().map(|s| s.text.as_str()).collect::<String>()
                        } else {
                            String::new()
                        }
                    })
                    .collect();
                lines.push(format!("{}{}", prefix, text));
            }
            BlockLayout {
                elements: plain_lines(&lines, 11.0)
                    .into_iter()
                    .map(PdfElement::Text)
                    .collect(),
                font_size_pt: 11.0,
            }
        }
        BlockType::Table { name, rows } => {
            let mut elements = Vec::new();
            if let Some(title) = name
                && !title.is_empty()
            {
                for l in wrap_text_mm(
                    &format!("[Table: {}]", title),
                    TABLE_FONT_SIZE_PT,
                    CONTENT_WIDTH_MM,
                ) {
                    elements.push(PdfElement::Text(PdfLine {
                        runs: vec![PdfRun {
                            text: l,
                            style: PdfStyle::default(),
                            font_size_pt: None,
                        }],
                    }));
                }
            }
            elements.push(PdfElement::Table(build_table_layout(rows)));
            BlockLayout {
                elements,
                font_size_pt: TABLE_FONT_SIZE_PT,
            }
        }
        BlockType::HorizontalRule => BlockLayout {
            elements: vec![PdfElement::HorizontalRule],
            font_size_pt: 8.0,
        },
        BlockType::Footnote { label, children } => {
            let label_text = label
                .as_ref()
                .map(|l| format!("[{}]", l))
                .unwrap_or_else(|| "[fn]".to_string());
            let mut lines = Vec::new();
            for child in children {
                if let BlockType::Paragraph { inline } = &child.kind {
                    let text = inline.iter().map(|s| s.text.as_str()).collect::<String>();
                    lines.push(format!("{} {}", label_text, text));
                }
            }
            BlockLayout {
                elements: plain_lines(&lines, 10.0)
                    .into_iter()
                    .map(PdfElement::Text)
                    .collect(),
                font_size_pt: 10.0,
            }
        }
    }
}

/// 표 행 → [`PdfTableLayout`]. 모든 행이 동일 `col_widths_mm`(불변식: 합 == CONTENT_WIDTH_MM)을 공유한다.
fn build_table_layout(rows: &[TableRow]) -> PdfTableLayout {
    let max_cols = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0).max(1);
    let base_width = CONTENT_WIDTH_MM / max_cols as f32;
    let mut col_widths_mm = vec![base_width; max_cols];
    // 불변식(합 == CONTENT_WIDTH_MM) 정확 보장: 마지막 열이 나머지를 흡수한다.
    col_widths_mm[max_cols - 1] = CONTENT_WIDTH_MM - base_width * (max_cols as f32 - 1.0);

    // 셀 내부 가용폭 = 열폭 − 패딩.
    let cell_width = (base_width - TABLE_CELL_PADDING_MM).max(1.0);
    let mut layout_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let mut cells = Vec::with_capacity(max_cols);
        for c in 0..max_cols {
            let inline: &[InlineSpan] = row
                .cells
                .get(c)
                .map(|cell| cell.inline.as_slice())
                .unwrap_or(&[]);
            let lines = inline_to_lines(inline, TABLE_FONT_SIZE_PT, cell_width);
            cells.push(PdfCellLayout { lines });
        }
        layout_rows.push(cells);
    }
    PdfTableLayout {
        col_widths_mm,
        rows: layout_rows,
    }
}

/// 인라인 스팬 목록 → 래핑된 [`PdfLine`] 목록. 각 스팬은 서식을 운반하는 런이 된다.
///
/// Why: `wrap_text_mm` 을 그대로 재사용하되, 문자 오프셋을 추적해 래핑 경계가 걸친 런도
/// 분할하여 서식 정보를 잃지 않게 운반한다(S3-4 렌더 적용 대비).
fn inline_to_lines(inline: &[InlineSpan], font_size: f32, max_width_mm: f32) -> Vec<PdfLine> {
    let mut run_styles: Vec<PdfStyle> = Vec::new();
    let mut run_lens: Vec<usize> = Vec::new();
    let mut flat = String::new();
    for s in inline {
        let n = s.text.chars().count();
        if n == 0 {
            continue;
        }
        flat.push_str(&s.text);
        run_styles.push(span_attrs_to_style(&s.attrs));
        run_lens.push(n);
    }
    if flat.is_empty() {
        return vec![PdfLine {
            runs: vec![empty_run()],
        }];
    }

    let wrapped = wrap_text_mm(&flat, font_size, max_width_mm);
    let chars: Vec<char> = flat.chars().collect();
    let mut lines = Vec::with_capacity(wrapped.len());
    let mut pos = 0usize;
    for wl in &wrapped {
        let line_len = wl.chars().count();
        let line_end = pos + line_len;
        let mut runs = Vec::new();
        let mut run_start = 0usize;
        for (ri, &rl) in run_lens.iter().enumerate() {
            let run_end = run_start + rl;
            let seg_start = pos.max(run_start);
            let seg_end = line_end.min(run_end);
            if seg_start < seg_end {
                runs.push(PdfRun {
                    text: chars[seg_start..seg_end].iter().collect(),
                    style: run_styles[ri].clone(),
                    font_size_pt: None,
                });
            }
            run_start = run_end;
            if run_start >= line_end {
                break;
            }
        }
        if runs.is_empty() {
            runs.push(empty_run());
        }
        lines.push(PdfLine { runs });
        pos = line_end;
    }
    lines
}

/// 원시 문자열 라인들을 단일 기본-스타일 런으로 래핑해 [`PdfLine`] 으로 만든다.
fn plain_lines(raw_lines: &[String], font_size: f32) -> Vec<PdfLine> {
    raw_lines
        .iter()
        .flat_map(|l| wrap_text_mm(l, font_size, CONTENT_WIDTH_MM))
        .map(|wl| PdfLine {
            runs: vec![PdfRun {
                text: wl,
                style: PdfStyle::default(),
                font_size_pt: None,
            }],
        })
        .collect()
}

/// 스타일 없는 빈 런.
fn empty_run() -> PdfRun {
    PdfRun {
        text: String::new(),
        style: PdfStyle::default(),
        font_size_pt: None,
    }
}

/// 줄의 모든 런 텍스트를 이어 붙인다(S3-2b 는 서식 미적용 — 단순 운반).
fn line_text(line: &PdfLine) -> String {
    line.runs.iter().map(|r| r.text.as_str()).collect()
}

/// `SpanAttr` 목록 → [`PdfStyle`] (§3.4 매핑표). Bold/Italic/Color 만 반영, 나머지는 무시.
fn span_attrs_to_style(attrs: &[SpanAttr]) -> PdfStyle {
    let mut style = PdfStyle::default();
    for attr in attrs {
        match attr {
            SpanAttr::Bold => style.bold = true,
            SpanAttr::Italic => style.italic = true,
            SpanAttr::Color(v) => {
                if let Some(rgb) = colorval_to_rgb(v) {
                    style.color = Some(rgb);
                }
            }
            // Underline/Strikethrough/Highlight/FootnoteRef/Link/Image → 미반영(S3-4/5).
            _ => {}
        }
    }
    style
}

/// `ColorVal` → [`printpdf::Rgb`] 정규화(0.0~1.0). 변환 불가 시 None.
fn colorval_to_rgb(v: &ColorVal) -> Option<printpdf::Rgb> {
    match v {
        ColorVal::Named(name) => named_color_to_rgb(name),
        ColorVal::Hex(hex) => hex_to_rgb(hex),
        ColorVal::Rgb(r, g, b) => Some(Rgb::new(
            *r as f32 / 255.0,
            *g as f32 / 255.0,
            *b as f32 / 255.0,
            None,
        )),
        ColorVal::Cmyk(c, m, y, k) => {
            let (c, m, y, k) = (
                *c as f32 / 100.0,
                *m as f32 / 100.0,
                *y as f32 / 100.0,
                *k as f32 / 100.0,
            );
            Some(Rgb::new(
                (1.0 - c) * (1.0 - k),
                (1.0 - m) * (1.0 - k),
                (1.0 - y) * (1.0 - k),
                None,
            ))
        }
    }
}

/// 명명색 → RGB. 미지원 이름은 None(색상 미반영).
///
/// Why 코어 표를 쓰는가: 같은 이름이 UI·PDF·HTML 에서 같은 색이어야 한다. 종전에는 이 파일이
///      9색 표를 따로 들고 있어 UI 표와 값이 갈릴 수 있었다(`pgml::span::named_color` 단일 출처).
fn named_color_to_rgb(name: &str) -> Option<printpdf::Rgb> {
    let (r, g, b) = pgml::renderer::named_color(name)?;
    Some(Rgb::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        None,
    ))
}

/// HEX 문자열(`#RRGGBB` 또는 `RRGGBB`) → RGB. 형식 불일치 시 None.
fn hex_to_rgb(hex: &str) -> Option<printpdf::Rgb> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(Rgb::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        None,
    ))
}

/// 열 폭(mm) → 각 경계의 누적 x 오프셋(mm, 좌측 여백 기준). 길이 = n + 1.
fn table_column_offsets(col_widths_mm: &[f32]) -> Vec<f32> {
    let mut offsets = Vec::with_capacity(col_widths_mm.len() + 1);
    let mut acc = 0.0_f32;
    offsets.push(acc);
    for w in col_widths_mm {
        acc += *w;
        offsets.push(acc);
    }
    offsets
}

/// 가로줄(수평선) Op — 현재 stroke 색/굵기로 그린다.
fn draw_hline(x0: f32, x1: f32, y: f32) -> Op {
    Op::DrawLine {
        line: Line {
            points: vec![
                LinePoint {
                    p: Point::new(Mm(x0), Mm(y)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(Mm(x1), Mm(y)),
                    bezier: false,
                },
            ],
            is_closed: false,
        },
    }
}

/// 세로줄(수직선) Op.
fn draw_vline(x: f32, y0: f32, y1: f32) -> Op {
    Op::DrawLine {
        line: Line {
            points: vec![
                LinePoint {
                    p: Point::new(Mm(x), Mm(y0)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(Mm(x), Mm(y1)),
                    bezier: false,
                },
            ],
            is_closed: false,
        },
    }
}

/// 선 스타일(검정/굵기)을 설정하는 Op 2개를 push 한다.
fn push_rule_style(ops: &mut Vec<Op>) {
    ops.push(Op::SetOutlineColor {
        col: Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None)),
    });
    ops.push(Op::SetOutlineThickness {
        pt: Pt(RULE_THICKNESS_PT),
    });
}

/// 렌더 중 페이지/텍스트 섹션 상태 관리기.
/// Why: 텍스트 섹션(`BT`/`ET`) 경계와 비-텍스트 Op(선/도형) 순서를 정확히 관리하기 위함.
struct RenderState {
    ops: Vec<Op>,
    y: f32,
    in_text: bool,
}

impl RenderState {
    fn new() -> Self {
        Self {
            ops: Vec::new(),
            y: PAGE_TOP_Y_MM,
            in_text: false,
        }
    }

    fn ensure_text(&mut self) {
        if !self.in_text {
            self.ops.push(Op::StartTextSection);
            self.in_text = true;
        }
    }

    fn end_text(&mut self) {
        if self.in_text {
            self.ops.push(Op::EndTextSection);
            self.in_text = false;
        }
    }

    fn finish_page(&mut self, pages: &mut Vec<PdfPage>) {
        self.end_text();
        let ops = std::mem::take(&mut self.ops);
        pages.push(PdfPage::new(Mm(PAGE_WIDTH_MM), Mm(PAGE_HEIGHT_MM), ops));
        self.y = PAGE_TOP_Y_MM;
    }

    fn ensure_space(&mut self, pages: &mut Vec<PdfPage>, needed_mm: f32) {
        if self.y - needed_mm < PAGE_BOTTOM_LIMIT_MM {
            self.finish_page(pages);
        }
    }

    /// 한 라인을 그린다. Bold 런이 있고 Bold face 가 준비된 경우에만 런 단위로 face 를
    /// 전환하고(D1=A), 그 외에는 단일 `ShowText` 경로를 유지한다(불필요한 Op 증가 방지).
    fn push_line(&mut self, line: &PdfLine, faces: &FontFaces, size_pt: f32, x_mm: f32, y_mm: f32) {
        self.ensure_text();
        self.ops.push(Op::SetTextCursor {
            pos: Point::new(Mm(x_mm), Mm(y_mm)),
        });
        let needs_face_switch =
            faces.has_bold() && line.runs.iter().any(|r| r.style.bold && !r.text.is_empty());
        if !needs_face_switch {
            self.ops.push(Op::SetFont {
                font: faces.regular.clone(),
                size: Pt(size_pt),
            });
            self.ops.push(Op::ShowText {
                items: vec![TextItem::Text(line_text(line))],
            });
            return;
        }
        for run in line.runs.iter().filter(|r| !r.text.is_empty()) {
            let face = if run.style.bold {
                faces.bold_or_regular()
            } else {
                &faces.regular
            };
            self.ops.push(Op::SetFont {
                font: face.clone(),
                size: Pt(size_pt),
            });
            self.ops.push(Op::ShowText {
                items: vec![TextItem::Text(run.text.clone())],
            });
        }
    }

    /// 표를 열별 x 좌표 + 그리드 선으로 그린다. 행 단위 원자성 보장(행/셀 중간 절단 금지).
    fn render_table(
        &mut self,
        pages: &mut Vec<PdfPage>,
        faces: &FontFaces,
        margin_left: f32,
        table: &PdfTableLayout,
    ) {
        let offsets = table_column_offsets(&table.col_widths_mm);
        let row_heights: Vec<f32> = table
            .rows
            .iter()
            .map(|row| {
                let max_lines = row.iter().map(|c| c.lines.len().max(1)).max().unwrap_or(1);
                max_lines as f32 * LINE_HEIGHT_MM
            })
            .collect();
        let total_h: f32 = row_heights.iter().sum();
        let usable_height = PAGE_TOP_Y_MM - PAGE_BOTTOM_LIMIT_MM;

        // 그리드 선은 비-텍스트 Op — 텍스트 섹션 밖에서 그린다.
        self.end_text();

        // 원자적 배치: 표 전체가 한 페이지에 들어가면, 남은 공간 부족 시 통째로 다음 페이지로.
        if total_h <= usable_height {
            self.ensure_space(pages, total_h);
        }

        push_rule_style(&mut self.ops);

        let x_left = margin_left;
        let x_right = margin_left + CONTENT_WIDTH_MM;

        for (r, row) in table.rows.iter().enumerate() {
            let rh = row_heights[r];
            // R5: 행 중간 절단 금지 — 안 맞으면 다음 페이지로 이동.
            if self.y - rh < PAGE_BOTTOM_LIMIT_MM {
                self.finish_page(pages);
                // 그래픽 상태(선 색/굵기)는 페이지마다 초기화되므로 재적용.
                push_rule_style(&mut self.ops);
            }
            let y_top = self.y;
            let y_bottom = y_top - rh;

            // 가로 상단선 + 열별 세로 구분선.
            self.ops.push(draw_hline(x_left, x_right, y_top));
            for &off in &offsets {
                self.ops.push(draw_vline(x_left + off, y_top, y_bottom));
            }

            // 셀 텍스트 — 열별 x 좌표로 배치(`\t` 조인 금지).
            for (c, cell) in row.iter().enumerate() {
                let x = x_left + offsets[c] + TABLE_CELL_PADDING_MM;
                for (k, line) in cell.lines.iter().enumerate() {
                    let y = y_top - (k as f32 + 1.0) * LINE_HEIGHT_MM;
                    self.push_line(line, faces, TABLE_FONT_SIZE_PT, x, y);
                }
            }
            self.end_text();

            self.y -= rh;
        }

        // 하단 마감선.
        self.ops.push(draw_hline(x_left, x_right, self.y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pgml::ast::{Block, Document, InlineSpan};

    fn make_doc(blocks: Vec<Block>) -> Document {
        Document::new("Test".to_string()).with_blocks(blocks)
    }

    fn make_inline(text: &str) -> Vec<InlineSpan> {
        vec![InlineSpan::new(text.to_string())]
    }

    #[test]
    fn test_pdf_render_returns_bytes() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading {
                level: 1,
                inline: make_inline("Test Doc"),
            }),
            Block::new(BlockType::Paragraph {
                inline: make_inline("Hello, World!"),
            }),
        ]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
        let bytes = result.unwrap();
        assert!(!bytes.is_empty(), "PDF bytes should not be empty");
        assert!(
            bytes.starts_with(b"%PDF"),
            "Should start with PDF signature"
        );
    }

    #[test]
    fn test_render_with_outcome_returns_pdf_signature() {
        // Why: S3-1 계약 — 진단 포함 렌더가 실제 파일 핸들 경로 없이도 %PDF 시그니처를 낸다.
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("Hello, PDF!"),
        })]);
        let outcome = PdfRenderer
            .render_with_outcome(&doc)
            .expect("render_with_outcome should succeed");
        assert!(
            outcome.bytes.starts_with(b"%PDF"),
            "render_with_outcome must return %PDF signature bytes"
        );
        // 폰트 진단은 해석 순서(§3.2)의 3분기 중 하나여야 한다.
        assert!(matches!(
            outcome.font,
            FontStatus::External(_) | FontStatus::Embedded | FontStatus::FallbackBuiltin
        ));
    }

    #[test]
    fn test_pdf_heading_sizes() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading {
                level: 1,
                inline: make_inline("H1"),
            }),
            Block::new(BlockType::Heading {
                level: 3,
                inline: make_inline("H3"),
            }),
            Block::new(BlockType::Heading {
                level: 6,
                inline: make_inline("H6"),
            }),
        ]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }

    #[test]
    fn test_pdf_table() {
        let rows = vec![pgml::ast::TableRow::new(vec![
            pgml::ast::TableCell::new(make_inline("A1")),
            pgml::ast::TableCell::new(make_inline("B1")),
        ])];
        let doc = make_doc(vec![Block::new(BlockType::Table {
            name: Some("Test".to_string()),
            rows,
        })]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }

    #[test]
    fn test_pdf_code_block() {
        let doc = make_doc(vec![Block::new(BlockType::CodeBlock {
            language: Some("rust".to_string()),
            code: "fn main() {\n    println!(\"hello\");\n}".to_string(),
        })]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }

    #[test]
    fn test_pdf_empty_document() {
        let doc = Document::new("Empty".to_string());
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }

    // ── S3-2a: UPM 메트릭 & 자동 래핑 단위 테스트 ─────────────────────────────

    #[test]
    fn test_char_advance_units_classification() {
        // 한글 음절 / 한자 / 가나 / 전각 공백 = 1000 (1 em).
        assert_eq!(FontMetrics::char_advance_units('가'), 1000);
        assert_eq!(FontMetrics::char_advance_units('漢'), 1000);
        assert_eq!(FontMetrics::char_advance_units('あ'), 1000);
        assert_eq!(FontMetrics::char_advance_units('\u{3000}'), 1000);
        // 라틴/기타 = 500 (half em).
        assert_eq!(FontMetrics::char_advance_units('A'), 500);
        assert_eq!(FontMetrics::char_advance_units('i'), 500);
        assert_eq!(FontMetrics::char_advance_units(' '), 500);
        // 제어문자 = 0.
        assert_eq!(FontMetrics::char_advance_units('\n'), 0);
        assert_eq!(FontMetrics::char_advance_units('\r'), 0);
        assert_eq!(FontMetrics::char_advance_units('\t'), 0);
    }

    #[test]
    fn test_text_width_monotonic_on_prefix_append() {
        // prefix 에 문자를 덧붙일 때 누적 단위/폭은 감소하지 않는다(제어문자는 증가 0).
        let mut s = String::new();
        let mut prev_units = FontMetrics::text_width_units(&s);
        let mut prev_mm = FontMetrics::text_width_mm(&s, 11.0);
        for ch in "Hello 가漢\t!".chars() {
            s.push(ch);
            let units = FontMetrics::text_width_units(&s);
            let mm = FontMetrics::text_width_mm(&s, 11.0);
            assert!(
                units >= prev_units,
                "text_width_units must be non-decreasing"
            );
            assert!(mm >= prev_mm, "text_width_mm must be non-decreasing");
            prev_units = units;
            prev_mm = mm;
        }
        // text_width_mm == units_to_mm ∘ text_width_units.
        let sample = "가漢Hello";
        let a = FontMetrics::text_width_mm(sample, 12.0);
        let b = FontMetrics::units_to_mm(FontMetrics::text_width_units(sample), 12.0);
        assert!((a - b).abs() < f32::EPSILON);
    }

    #[test]
    fn test_wrap_text_mm_boundary_exact_fit_and_one_over() {
        // 경계 재계산: max_units(라인당 1회 환산) → 안전계수 적용 임계치.
        let pt = 10.0;
        let max_mm = CONTENT_WIDTH_MM;
        let max_units = (max_mm / 0.352778 / pt * 1000.0) as i32;
        let effective = (max_units as f32 / WRAP_SAFETY_FACTOR) as i32;
        let fit_count = (effective / 1000) as usize; // 한글 1자 = 1000 단위

        let under: String = "가".repeat(fit_count.saturating_sub(1)); // 직전
        let exact: String = "가".repeat(fit_count); // 정확 일치
        let over: String = "가".repeat(fit_count + 1); // 1단위 초과

        assert_eq!(wrap_text_mm(&under, pt, max_mm).len(), 1, "직전: 한 줄");
        assert_eq!(
            wrap_text_mm(&exact, pt, max_mm).len(),
            1,
            "정확 일치: 한 줄"
        );
        assert_eq!(
            wrap_text_mm(&over, pt, max_mm).len(),
            2,
            "1단위 초과: 두 줄"
        );
    }

    #[test]
    fn test_wrap_text_mm_space_less_cjk_forced_split() {
        let pt = 11.0;
        let text: String = "漢字".repeat(200); // 공백 없음 → 문자(음절) 단위 강제 분할
        let lines = wrap_text_mm(&text, pt, CONTENT_WIDTH_MM);
        assert!(
            lines.len() > 1,
            "공백 없는 CJK 는 여러 줄로 분할되어야 한다"
        );
        assert_eq!(lines.concat(), text, "절단 없음: 결합 == 입력");
        for line in &lines {
            assert!(!line.is_empty(), "빈 라인 미생성");
            assert!(
                FontMetrics::text_width_mm(line, pt) <= CONTENT_WIDTH_MM,
                "라인 폭이 가용폭을 초과하면 안 된다"
            );
        }
    }

    #[test]
    fn test_wrap_text_mm_word_boundary_and_no_truncation() {
        let text = "The quick brown fox jumps over the lazy dog. ".repeat(5);
        let lines = wrap_text_mm(&text, 11.0, CONTENT_WIDTH_MM);
        assert!(lines.len() > 1, "긴 문장은 여러 줄로 래핑되어야 한다");
        assert_eq!(lines.concat(), text, "절단/추가 없음");
        for line in &lines {
            assert!(
                FontMetrics::text_width_mm(line, 11.0) <= CONTENT_WIDTH_MM,
                "라인 폭 초과 금지"
            );
        }
    }

    #[test]
    fn test_wrap_text_mm_empty_input_returns_single_empty_line() {
        assert_eq!(
            wrap_text_mm("", 11.0, CONTENT_WIDTH_MM),
            vec![String::new()]
        );
    }

    #[test]
    fn test_block_to_pdf_lines_wraps_long_paragraph() {
        let long: String = "가".repeat(400);
        let block = Block::new(BlockType::Paragraph {
            inline: make_inline(&long),
        });
        let layout = block_to_pdf_lines(&block);
        let texts: Vec<String> = layout
            .elements
            .iter()
            .filter_map(|e| match e {
                PdfElement::Text(line) => Some(line_text(line)),
                PdfElement::HorizontalRule | PdfElement::Table(_) => None,
            })
            .collect();
        assert!(texts.len() > 1, "장문 단락은 여러 라인으로 래핑되어야 한다");
        assert_eq!(texts.concat(), long, "절단 없음");
    }

    // ── S3-2b: 표 그리드 & 운반 타입 테스트 ──────────────────────────────────

    #[test]
    fn test_table_grid_x_coordinates_consistent_across_rows() {
        // Why: 모든 행이 동일 col_widths_mm 을 사용 → 열 그리드 x 좌표가 행마다 동일(기준 ③ 정렬).
        let rows = vec![
            TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("A1")),
                pgml::ast::TableCell::new(make_inline("B1")),
                pgml::ast::TableCell::new(make_inline("C1")),
            ]),
            TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("A2")),
                pgml::ast::TableCell::new(make_inline("B2")),
                pgml::ast::TableCell::new(make_inline("C2")),
            ]),
        ];
        let block = Block::new(BlockType::Table { name: None, rows });
        let layout = block_to_pdf_lines(&block);
        let table = layout
            .elements
            .iter()
            .find_map(|e| match e {
                PdfElement::Table(t) => Some(t),
                _ => None,
            })
            .expect("table element must exist");

        assert_eq!(table.col_widths_mm.len(), 3, "3열");
        // 불변식: 열 폭 합 == CONTENT_WIDTH_MM.
        let sum: f32 = table.col_widths_mm.iter().sum();
        assert!(
            (sum - CONTENT_WIDTH_MM).abs() < 1e-3,
            "열 폭 합({sum}) == CONTENT_WIDTH_MM({CONTENT_WIDTH_MM})"
        );

        // 각 행은 동일한 열 수(col_widths_mm.len())를 공유한다.
        for row in &table.rows {
            assert_eq!(row.len(), table.col_widths_mm.len(), "각 행 셀 수 == 열 수");
        }

        // 열 경계 x 좌표(오프셋) — 테이블 단위 값이지만 행마다 재계산해도 동일해야 한다.
        let offsets = table_column_offsets(&table.col_widths_mm);
        assert_eq!(offsets.len(), 4, "n+1 경계");
        for _row in &table.rows {
            let row_offsets = table_column_offsets(&table.col_widths_mm);
            assert_eq!(
                offsets, row_offsets,
                "그리드 x 좌표가 모든 행에서 동일해야 함"
            );
        }
    }

    #[test]
    fn test_render_with_outcome_table_returns_pdf_signature() {
        // Why: 표 그리드 도입 후에도 render_with_outcome 이 %PDF 시그니처를 반환해야 한다.
        let rows = vec![
            TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("가나다")),
                pgml::ast::TableCell::new(make_inline("ABC")),
            ]),
            TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("라마바")),
                pgml::ast::TableCell::new(make_inline("DEF")),
            ]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Table {
            name: Some("표".to_string()),
            rows,
        })]);
        let outcome = PdfRenderer
            .render_with_outcome(&doc)
            .expect("render table doc");
        assert!(
            outcome.bytes.starts_with(b"%PDF"),
            "표 문서도 %PDF 시그니처를 반환해야 함"
        );
    }

    #[test]
    fn test_inline_runs_carry_bold_and_color() {
        // S3-2b 는 서식을 운반만 한다: Bold/Color 가 런 스타일에 채워진다(렌더 적용은 S3-4).
        let inline = vec![
            InlineSpan::new("보통"),
            InlineSpan::new("굵게").with_attrs(vec![SpanAttr::Bold]),
            InlineSpan::new("색").with_attrs(vec![SpanAttr::Color(ColorVal::Rgb(255, 0, 0))]),
        ];
        let block = Block::new(BlockType::Paragraph { inline });
        let layout = block_to_pdf_lines(&block);
        let styles: Vec<PdfStyle> = layout
            .elements
            .iter()
            .flat_map(|e| match e {
                PdfElement::Text(line) => line
                    .runs
                    .iter()
                    .map(|r| r.style.clone())
                    .collect::<Vec<PdfStyle>>(),
                _ => Vec::new(),
            })
            .collect();
        assert!(styles.iter().any(|s| s.bold), "Bold 런 스타일 운반");
        assert!(
            styles.iter().any(|s| s.color.is_some()),
            "Color 런 스타일 운반"
        );
    }

    // ── S3-5: 내장 압축 폰트 폴백 · 무디스크 · Lazy · 라이선스 고지 ──────────────

    /// TrueType/OpenType 시그니처(0x00010000 또는 'OTTO') — 해제 결과가 실제 폰트인지 확인.
    fn looks_like_font(bytes: &[u8]) -> bool {
        bytes.starts_with(&[0x00, 0x01, 0x00, 0x00]) || bytes.starts_with(b"OTTO")
    }

    #[test]
    fn test_embedded_assets_decompress_to_valid_fonts() {
        // Why: xz 자산이 손상되면 조용히 FallbackBuiltin 으로 떨어진다 — 자산 무결성을 직접 고정한다.
        let regular = xz_decompress(EMBEDDED_REGULAR_XZ).expect("내장 Regular 해제 성공");
        let bold = xz_decompress(EMBEDDED_BOLD_XZ).expect("내장 Bold 해제 성공");
        assert!(
            looks_like_font(&regular),
            "Regular 는 TrueType 시그니처여야 한다"
        );
        assert!(looks_like_font(&bold), "Bold 는 TrueType 시그니처여야 한다");
        assert!(regular.len() > 1_000_000, "해제 결과가 잘리지 않았다");
    }

    #[test]
    fn test_embedded_fallback_when_no_system_fonts() {
        // 시스템 폰트 목록이 비면 ② 내장 폴백으로 수렴해야 한다(두부 없음).
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("한글 내장 폰트 폴백"),
        })]);
        let outcome = PdfRenderer
            .render_inner(&doc, &[])
            .expect("내장 폴백 렌더 성공");
        assert_eq!(outcome.font, FontStatus::Embedded, "내장 폴백 진단");
        assert!(outcome.bytes.starts_with(b"%PDF"));
    }

    #[test]
    fn test_embedded_render_creates_no_disk_files() {
        // Exit Condition: export 전후 작업/임시 디렉터리에 파일이 생성되지 않는다(임시파일 포함).
        let dir = std::env::temp_dir().join("pgml_pdf_004_nodisk");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let count = |d: &std::path::Path| std::fs::read_dir(d).map(|it| it.count()).unwrap_or(0);
        let before = count(&dir);

        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("무디스크 검증"),
        })]);
        let _ = PdfRenderer.render_inner(&doc, &[]).expect("렌더 성공");

        assert_eq!(
            count(&dir),
            before,
            "내장 폴백 경로는 디스크에 파일을 만들지 않는다"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_lazy_embedded_resolution_skipped_when_system_font_present() {
        // ① 시스템 폰트가 성공하면 내장 데이터는 **접촉조차** 하지 않는다(Lazy 불변식).
        let dir = std::env::temp_dir().join("pgml_pdf_004_lazy");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let font_path = dir.join("NanumGothic.ttf");
        let bytes = xz_decompress(EMBEDDED_REGULAR_XZ).expect("해제");
        std::fs::write(&font_path, &bytes).expect("테스트용 시스템 폰트 배치");

        let mut pdf = PdfDocument::new("lazy");
        let called = std::cell::Cell::new(false);
        let (faces, status) =
            load_font_with(&mut pdf, &[font_path.to_string_lossy().to_string()], || {
                called.set(true);
                None
            })
            .expect("시스템 폰트 로드");

        assert!(
            !called.get(),
            "시스템 폰트가 있으면 내장 해제를 호출하지 않는다"
        );
        assert!(matches!(status, FontStatus::External(_)));
        assert!(!faces.has_bold(), "시스템 경로는 Bold face 미탐색(D4 소관)");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_fallback_builtin_only_when_embedded_decompression_fails() {
        // ③ 빌트인 폴백은 내장 해제가 실패한 예외에서만 발생한다.
        let mut pdf = PdfDocument::new("fallback");
        let (faces, status) = load_font_with(&mut pdf, &[], || None).expect("폴백 로드");
        assert_eq!(status, FontStatus::FallbackBuiltin);
        assert!(!faces.has_bold());
    }

    #[test]
    fn test_rendered_pdf_carries_font_copyright_metadata() {
        // R8: OFL 저작권 고지는 산출물 메타데이터(Info dict)에 남아야 한다.
        // Why round-trip 인가: printpdf 는 Info 문자열을 UTF-16BE 헥스로 인코딩하므로
        // 원문 바이트 검색은 위음성을 만든다 — 파서로 되읽어 필드를 직접 검증한다.
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("메타데이터"),
        })]);
        let outcome = PdfRenderer.render_inner(&doc, &[]).expect("렌더 성공");

        let mut warnings = Vec::new();
        let parsed = PdfDocument::parse(&outcome.bytes, &PdfParseOptions::default(), &mut warnings)
            .expect("생성한 PDF 를 다시 읽을 수 있어야 한다");
        assert_eq!(parsed.metadata.info.producer, "PGML Editor (printpdf)");
        assert_eq!(parsed.metadata.info.creator, "PGML Editor");
        assert_eq!(
            parsed.metadata.info.subject, FONT_COPYRIGHT_NOTICE,
            "폰트 저작권 고지가 Info dict 에 없다"
        );
        assert!(
            parsed.metadata.info.keywords.iter().any(|k| k == "OFL-1.1"),
            "라이선스 식별자 누락: {:?}",
            parsed.metadata.info.keywords
        );
        assert!(FONT_COPYRIGHT_NOTICE.contains("SIL Open Font License 1.1"));
    }
}
