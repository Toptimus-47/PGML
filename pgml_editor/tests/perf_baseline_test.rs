//! 성능 기준선 측정 하네스 (A3 — `plan_suggested` §8 "성능 기준선 미측정" 해소).
//!
//! Why 별도 파일 + `#[ignore]` 인가: 측정은 **제품 동작을 바꾸지 않는 계측**이므로 기본 게이트
//! (`cargo test --workspace`) 시간에 영향을 주면 안 된다. 측정할 때만 명시 실행한다.
//!
//! ```text
//! cargo test -p pgml_editor --release --test perf_baseline -- --ignored --nocapture
//! ```
//!
//! 계측 단계는 에디터의 실제 경로와 동일하게 4단계다.
//! 1. **tokenize** — [`Lexer::tokenize()`] 단독 (토큰 수 포함)
//! 2. **parse** — [`pgml::parse_pgml()`] (내부에서 tokenize 를 다시 수행하므로 parse ≥ tokenize)
//! 3. **render** — `UIRenderer::render_with_raw_lines()` (AST → `Vec<ProcessedLine>`)
//! 4. **model** — `document_to_line_model()` (ProcessedLine → Slint `VecModel<LineData>`)
//!
//! 결과는 `.local_data/perf/baseline.md` 에 기록한다(작업 산출물 격리 규칙).
//! 수치는 실행 환경 의존이므로 **측정값을 제품 계약으로 승격하지 않는다** — 회귀 비교용 기준선이다.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use pgml::lexer::Lexer;
use pgml_editor::editor_adapter::document_to_line_model;
use pgml_editor::ui_renderer::UIRenderer;
// Why: `ModelRc::row_count()` 는 trait 메서드다 — `slint::Model` 이 스코프에 있어야 계측이 컴파일된다.
use slint::Model;

/// 기준선 대상 문서 크기(논리 라인 수). 문헌/노트 규모: 짧은 노트 → 대형 문서.
const SIZES: [usize; 3] = [1_000, 10_000, 100_000];

/// 중앙값 산출용 반복 횟수. 최초 1회는 워밍업으로 버린다.
const REPEATS: usize = 3;

/// 측정 대상 크기. `PERF_SIZES=1000,10000` 으로 덮어쓸 수 있다.
///
/// Why 환경변수인가: 릴리스 빌드는 Slint 스택 전체를 새로 컴파일해야 해서 수 분이 걸린다.
///      빠른 1차 계측(디버그)과 정밀 계측(릴리스)을 **같은 하네스로** 수행하려면 크기를 줄일 수 있어야 한다.
fn target_sizes() -> Vec<usize> {
    std::env::var("PERF_SIZES")
        .ok()
        .map(|raw| {
            raw.split(',')
                .filter_map(|s| s.trim().parse::<usize>().ok())
                .collect::<Vec<_>>()
        })
        .filter(|sizes| !sizes.is_empty())
        .unwrap_or_else(|| SIZES.to_vec())
}

/// 반복 횟수. `PERF_REPEATS=1` 로 줄일 수 있다(중앙값 대신 단일 표본).
fn repeats() -> usize {
    std::env::var("PERF_REPEATS")
        .ok()
        .and_then(|raw| raw.trim().parse::<usize>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(REPEATS)
}

/// 12라인의 "혼합 블록 단위" — 표·코드·목록·인용·헤더·가로줄을 모두 포함해
/// 블록별 렌더 경로가 모두 계측되게 한다.
fn unit_block(i: usize) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "[H2] 섹션 {i}");
    let _ = writeln!(
        s,
        "본문 문장 {i} — 한글과 ascii 가 섞인 문단입니다. 참고 https://example.org/{i}"
    );
    let _ = writeln!(s, "- 항목 A {i}");
    let _ = writeln!(s, "\t- 항목 B {i}");
    let _ = writeln!(s, "> 인용문 {i}");
    let _ = writeln!(s, "[TL(표 {i})]");
    let _ = writeln!(s, "A{i}\tB{i}\tC{i}");
    let _ = writeln!(s, "1\t2\t3");
    let _ = writeln!(s, "[/TBL]");
    let _ = writeln!(s, "[CD rust]");
    let _ = writeln!(s, "let x = {i};");
    let _ = writeln!(s, "[/CD]");
    s
}

/// 목표 라인 수 이상이 되는 혼합 문서를 만든다(블록 단위로만 자르므로 구문이 깨지지 않는다).
fn build_source(target_lines: usize) -> String {
    let blocks = target_lines.div_ceil(12).max(1);
    let mut src = String::new();
    let _ = writeln!(src, "[H1] 성능 기준선 문서");
    for i in 0..blocks {
        src.push_str(&unit_block(i));
    }
    src
}

type Measurement = (f64, f64, f64, f64, usize, usize, usize);

fn run_once(src: &str) -> Measurement {
    let t = Instant::now();
    let token_count = Lexer::new(src).tokenize().len();
    let tokenize_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    let doc = pgml::parse_pgml(src).expect("기준선 문서는 파싱에 성공해야 한다");
    let parse_ms = t.elapsed().as_secs_f64() * 1000.0;
    let block_count = doc.blocks.len();

    // 에디터와 동일한 raw_lines 규칙(`split('\n')`)을 쓴다 — `.lines()` 는 후행 빈 줄을 지운다.
    let raw_lines: Vec<String> = src.split('\n').map(str::to_string).collect();

    let t = Instant::now();
    let processed = UIRenderer.render_with_raw_lines(&doc, &raw_lines);
    let render_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    let model = document_to_line_model(&raw_lines, &processed);
    let model_ms = t.elapsed().as_secs_f64() * 1000.0;

    (
        tokenize_ms,
        parse_ms,
        render_ms,
        model_ms,
        token_count,
        block_count,
        model.row_count(),
    )
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// 산출물 경로 — **워크스페이스 루트**의 `.local_data/perf/baseline.md`.
///
/// Why 절대 경로 조립인가: `cargo test` 는 테스트 바이너리의 CWD 를 **패키지 루트**(`pgml_editor/`)로
///      잡는다. 상대 경로를 쓰면 규칙(모든 로컬 산출물은 `/.local_data`)을 위반한 위치에 파일이 생긴다.
fn report_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")))
        .join(".local_data/perf/baseline.md")
}

fn write_report(table: &str, reps: usize) {
    let path = report_path();
    let parent = path.parent().unwrap_or_else(|| Path::new(".local_data"));
    std::fs::create_dir_all(parent)
        .unwrap_or_else(|e| panic!("측정 산출물 디렉터리 생성 실패 {}: {e}", parent.display()));

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let mut out = String::new();
    let _ = writeln!(out, "# PGML Editor 성능 기준선 (A3)");
    let _ = writeln!(out);
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let _ = writeln!(
        out,
        "> 생성: UNIX epoch {stamp} · **{profile}** 빌드 · 중앙값 of {reps}회 (워밍업 1회 선행)"
    );
    let _ = writeln!(
        out,
        "> 재현: `PERF_SIZES=1000,10000,100000 cargo test -p pgml_editor --release --test perf_baseline_test -- --ignored --nocapture`"
    );
    let _ = writeln!(
        out,
        "> 주의: debug 수치는 릴리스 대비 절대 성능이 아니며 **회귀 비교용 상대 지표**로만 쓴다."
    );
    let _ = writeln!(
        out,
        "> 주의: `parse_ms` 는 내부 재토큰화를 포함한다(tokenize ≤ parse). 수치는 환경 의존이며 제품 계약이 아니다."
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "| 논리 라인 | 토큰화(ms) | 파싱(ms) | 렌더(ms) | 모델(ms) | 토큰 | 블록 | Slint 행 |"
    );
    let _ = writeln!(out, "|---:|---:|---:|---:|---:|---:|---:|---:|");
    out.push_str(table);

    std::fs::write(&path, &out)
        .unwrap_or_else(|e| panic!("측정 산출물 기록 실패 {}: {e}", path.display()));
    println!("{out}");
}

#[test]
#[ignore = "성능 기준선 계측 하네스 — 측정 시에만 실행 (--ignored)"]
fn perf_baseline_1k_10k_100k_lines() {
    let mut table = String::new();
    let reps = repeats();

    for size in target_sizes() {
        let src = build_source(size);
        let line_count = src.split('\n').count();

        // 워밍업: 할당기·캐시 예열 효과를 측정에서 제외한다.
        let _ = run_once(&src);

        let mut tokenize = Vec::with_capacity(reps);
        let mut parse = Vec::with_capacity(reps);
        let mut render = Vec::with_capacity(reps);
        let mut model = Vec::with_capacity(reps);
        let mut counts = (0usize, 0usize, 0usize);

        for _ in 0..reps {
            let (t, p, r, m, tok, blk, rows) = run_once(&src);
            tokenize.push(t);
            parse.push(p);
            render.push(r);
            model.push(m);
            counts = (tok, blk, rows);
        }

        let _ = writeln!(
            table,
            "| {line_count} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {} | {} |",
            median(&mut tokenize),
            median(&mut parse),
            median(&mut render),
            median(&mut model),
            counts.0,
            counts.1,
            counts.2
        );
    }

    write_report(&table, reps);
}
