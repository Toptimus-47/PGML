//! 검사 대장 → 대시보드 v2 생성기 + **검사 4**(대시보드 == 대장).
//!
//! # 왜 생성물인가
//!
//! 대시보드를 손으로 유지했더니 47항목 중 40항목이 대장에서 사라졌다(설계 §5). 손 유지 방식이
//! 이미 한 번 실패했으므로 그 반복을 구조로 막는다:
//!
//! - 항목 사실의 정본은 `plans/manual_verification_ledger.json` 하나이고,
//! - `plans/manual_verification_dashboard.html` 은 **생성물**이며,
//! - 둘이 어긋나면 이 파일의 **검사 4** 가 `cargo test` 에서 실패한다.
//!
//! # 왜 `#[ignore]` 하네스인가
//!
//! 생성은 산출이라 기본 게이트 시간에 영향을 줄 이유가 없다(`perf_baseline_test.rs` 선례, `D2=A`).
//! 새 바이너리도 만들지 않는다 — 툴체인 균일.
//!
//! ```text
//! cargo test -p pgml_editor --test manual_verification_dashboard_test -- --ignored --nocapture
//! ```
//!
//! # 입력은 컴파일 시점, 산출물은 런타임에 묶는다
//!
//! 대장은 `include_str!` 로 고정한다 — 대장을 고치면 rustc 가 재컴파일하므로 "대장만 바꾸고
//! 검사는 옛 내용으로 통과"하는 상태가 불가능하다. 반면 대시보드는 런타임에 `fs::read` 로 읽는다 —
//! 산출물은 **신선하게 읽는 것**이 검사의 목적이라 컴파일 시점에 고정할 이유가 없다.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// 항목 사실 정본 — 컴파일 시점 고정.
const LEDGER_JSON: &str = include_str!("../../plans/manual_verification_ledger.json");
/// 판정 규칙 정본 — 컴파일 시점 고정. 대시보드가 **참조**하는 문서라 함께 묶는다(복제 아님).
const CRITERIA_MD: &str = include_str!("../../plans/manual_verification_criteria.md");
/// 표현(셸·CSS·JS) 정본 — 항목 데이터는 0건이어야 한다.
const TEMPLATE: &str = include_str!("../../plans/manual_verification_dashboard.template.html");
/// 기준서 참조 문서의 경로 표기 — 화면에 출처로 표시한다.
const CRITERIA_SOURCE: &str = "plans/manual_verification_criteria.md";
/// 카드가 링크하는 절 — 이 앵커들이 기준서 HTML 에 실제로 있어야 링크가 살아 있다(검사 6).
const LINKED_CRITERIA_ANCHORS: &[&str] = &["crit-1-1", "crit-1-2", "crit-1-3", "crit-3", "crit-5"];
/// 템플릿의 데이터 주입 지점. 정확히 1개여야 한다.
const PAYLOAD_TOKEN: &str = "/*__LEDGER_PAYLOAD__*/";

/// 재생성 명령 — 실패 메시지에 그대로 찍는다(다음 행동을 고민하지 않게).
const REGENERATE_CMD: &str =
    "cargo test -p pgml_editor --test manual_verification_dashboard_test -- --ignored --nocapture";

/// Why `CARGO_MANIFEST_DIR` 기준인가: 작업 디렉터리에 의존하면 실행 위치에 따라 조용히 다른 파일을
/// 비교한다(cwd 가 `pgml_editor/` 인지 저장소 루트인지 갈린다).
fn plans_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../plans")
}

fn dashboard_path() -> PathBuf {
    plans_dir().join("manual_verification_dashboard.html")
}

fn str_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

/// 대장 JSON → `<script type="application/json">` 블록에 넣을 페이로드 문자열.
///
/// Why 스키마 구조체를 만들지 않는가: 형식 계약의 정본은 `manual_verification_ledger.schema.json`
/// 이다. 같은 필드를 Rust 구조체로 다시 적으면 정의가 두 곳이 되고 한쪽만 고치는 드리프트가 난다.
/// 그래서 `serde_json::Value` 로 경로를 따라간다.
fn payload_from_ledger(ledger_json: &str, criteria_markdown: &str) -> String {
    let ledger: Value = serde_json::from_str(ledger_json)
        .unwrap_or_else(|e| panic!("대장 JSON 파싱 실패 — 형식 계약 위반: {e}"));

    assert_eq!(
        ledger.get("schema_version").and_then(Value::as_u64),
        Some(2),
        "대장 schema_version 이 2가 아니다 — 생성기가 전제한 세대와 다르다"
    );

    let items = ledger
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    // legacy → MV-ID 이행 맵. **전역 유일**(검사 2)이라 이행이 결정적이다 —
    // 같은 구 ID 가 두 레코드에 걸리면 어느 판정이 이력인지 알 수 없다.
    let mut legacy: BTreeMap<String, String> = BTreeMap::new();
    for item in &items {
        let id = str_field(item, "id");
        let old_ids = item
            .get("legacy")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for old in old_ids {
            let Some(old_id) = old.as_str() else { continue };
            assert!(
                legacy.insert(old_id.to_string(), id.to_string()).is_none(),
                "legacy 중복: '{old_id}' 가 두 레코드에 매핑됐다(검사 2 위반)"
            );
        }
    }
    let legacy_map: Map<String, Value> = legacy
        .into_iter()
        .map(|(k, v)| (k, Value::String(v)))
        .collect();

    let payload = serde_json::json!({
        "store_key": str_field(&ledger, "store_key"),
        "domains": ledger.get("domains").cloned().unwrap_or(Value::Null),
        "items": items,
        "gaps": ledger.get("gaps").cloned().unwrap_or(Value::Null),
        "legacy": Value::Object(legacy_map),
        // Why 기준서를 함께 넣는가: 판정자가 규칙(§1 어휘·§3 증거·§5 절차)을 찾아 다른 파일을
        //      열지 않아도 되게 한다. **복제가 아니라 생성 시점 주입**이므로 정본은 여전히
        //      criteria.md 하나이고, 기준서가 바뀌면 검사 4 가 재생성을 강제한다.
        "criteria_html": criteria_html(criteria_markdown),
        "criteria_source": CRITERIA_SOURCE,
    });

    // Why pretty 인가: 한 줄로 직렬화하면 항목 하나를 고쳐도 51KB 라인이 통째로 바뀐다 —
    //      diff 가 "무엇이 바뀌었는지"를 못 보여주고 리뷰가 불가능해진다. 항목 단위 diff 를 남긴다.
    escape_for_script_block(
        &serde_json::to_string_pretty(&payload)
            .expect("페이로드 직렬화 실패 — Value 는 항상 직렬화 가능"),
    )
}

/// `<script>` 블록 안에서 조기 종료를 만드는 문자를 코드포인트로 치환한다.
///
/// Why `<` 를 막는가: 문자열 값에 `</script>` 가 들어오면 브라우저가 그 지점에서 블록을 닫아
/// 데이터가 스크립트 본문으로 새어 나간다. HTML 파서는 `<` 를 보지 않으면 블록을 닫지 않는다.
/// U+2028/U+2029 도 함께 막는다 — 줄 구분자로 취급되는 파서에서 문자열이 끊긴다.
fn escape_for_script_block(json: &str) -> String {
    json.replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// 대장 + 템플릿 → 대시보드 HTML **전체 바이트**. 순수 함수(같은 입력 → 같은 출력).
fn render_dashboard(ledger_json: &str, template: &str, criteria_markdown: &str) -> String {
    let token_count = template.matches(PAYLOAD_TOKEN).count();
    assert_eq!(
        token_count, 1,
        "템플릿의 데이터 주입 지점이 정확히 1개여야 한다(현재 {token_count}개) — \
         주입이 빠지면 대시보드가 빈 화면이 된다"
    );
    template.replace(
        PAYLOAD_TOKEN,
        &payload_from_ledger(ledger_json, criteria_markdown),
    )
}

/// 두 문자열의 첫 차이 지점을 사람이 읽을 수 있는 형태로 돌려준다.
fn first_diff(rendered: &str, committed: &str) -> String {
    let mut line_no = 1usize;
    let mut rendered_lines = rendered.lines();
    let mut committed_lines = committed.lines();
    loop {
        match (rendered_lines.next(), committed_lines.next()) {
            (Some(r), Some(c)) if r != c => {
                let cut = |s: &str| s.chars().take(200).collect::<String>();
                return format!(
                    "{line_no}행\n    재생성: {}\n    커밋본: {}",
                    cut(r),
                    cut(c)
                );
            }
            (Some(_), Some(_)) => line_no += 1,
            (Some(r), None) => {
                let r: String = r.chars().take(200).collect();
                return format!("{line_no}행 — 커밋본에 없는 내용이 생성됐다: {r}");
            }
            (None, Some(c)) => {
                let c: String = c.chars().take(200).collect();
                return format!("{line_no}행 — 커밋본에만 있는 내용이 남아 있다: {c}");
            }
            (None, None) => return "줄 차이 없음(개행만 다름)".to_string(),
        }
    }
}

/// **검사 4 — 대시보드 == 대장.** 이 테스트가 기본 게이트에서 도는 것이 핵심이다.
#[test]
fn dashboard_is_regenerated_from_ledger() {
    let rendered = render_dashboard(LEDGER_JSON, TEMPLATE, CRITERIA_MD);
    let path = dashboard_path();
    let committed = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => panic!(
            "대시보드 생성물을 읽지 못했다({}): {e}\n재생성: {REGENERATE_CMD}",
            path.display()
        ),
    };

    assert!(
        rendered == committed,
        "검사 4 실패 — 대장과 대시보드가 다르다. 대시보드를 손으로 고치지 말고 대장을 고친 뒤 재생성하라.\n  재생성: {REGENERATE_CMD}\n  첫 차이: {}",
        first_diff(&rendered, &committed)
    );
}

/// 템플릿에는 **항목 사실이 0건**이어야 한다 — 있으면 "항목은 한 번만 쓴다"가 깨진다.
#[test]
fn template_carries_no_item_facts() {
    let ledger: Value = serde_json::from_str(LEDGER_JSON).expect("대장 JSON 파싱 실패");
    for item in ledger["items"].as_array().expect("items 배열") {
        let id = str_field(item, "id");
        assert!(
            !TEMPLATE.contains(id),
            "템플릿에 항목 ID '{id}' 가 들어 있다 — 항목 사실은 대장에만 있어야 한다"
        );
    }
    assert!(
        !TEMPLATE.contains("pgml.manual-verify.v2"),
        "템플릿이 저장 키를 하드코딩했다 — 저장 키는 대장의 store_key 에서 읽어야 한다"
    );
}

/// 생성기 — 대시보드를 대장에서 다시 만든다. 생성할 때만 실행한다.
#[test]
#[ignore = "대시보드 v2 생성기 — 생성 시에만 실행 (--ignored)"]
fn regenerate_dashboard() {
    let rendered = render_dashboard(LEDGER_JSON, TEMPLATE, CRITERIA_MD);
    let path = dashboard_path();
    fs::write(&path, &rendered)
        .unwrap_or_else(|e| panic!("대시보드 쓰기 실패({}): {e}", path.display()));

    let ledger: Value = serde_json::from_str(LEDGER_JSON).expect("대장 JSON 파싱 실패");
    let n_items = ledger["items"].as_array().map(|a| a.len()).unwrap_or(0);
    let n_domains = ledger["domains"].as_array().map(|a| a.len()).unwrap_or(0);
    println!(
        "generated {} — {} bytes · items={} · n_domains={} · criteria_html={} bytes",
        path.display(),
        rendered.len(),
        n_items,
        n_domains,
        criteria_html(CRITERIA_MD).len()
    );
}

// ---------------------------------------------------------------------------
// 기준서 참조 — criteria.md → HTML (생성 시점 변환)
// ---------------------------------------------------------------------------

/// 기준서 마크다운 → HTML.
///
/// # 왜 직접 변환하는가
///
/// 기준서를 대시보드가 **참조**하게 하려면 브라우저가 읽을 수 있는 형태여야 한다. 마크다운 파서
/// 크레이트를 새로 들이지 않고, `criteria.md` 가 실제로 쓰는 문법만 지원하는 최소 변환기를 둔다
/// (제목 · 문단 · 목록 · 표 · 인용 · 코드 펜스 · 인라인 코드/굵게). 지원 밖 문법이 들어오면
/// 변환되지 않은 표식이 결과에 남아 [`criteria_html_has_no_unconverted_markdown`] 이 실패한다 —
/// 조용히 깨진 문서를 만들지 않는다.
///
/// Why Rust 쪽 변환인가: 대시보드는 생성물이고 **검사 4 가 바이트 비교**를 한다. 변환을 브라우저
/// JS 에 두면 기준서가 바뀌어도 커밋본과의 차이가 생성 시점에 드러나지 않는다. Rust 변환은
/// `include_str!` 로 기준서를 컴파일 시점에 묶으므로 기준서 드리프트가 곧 게이트 실패다.
fn criteria_html(markdown: &str) -> String {
    let src: Vec<&str> = markdown.lines().collect();
    let mut out = String::new();
    let mut fallback_counter = 0usize;
    let mut i = 0usize;

    while i < src.len() {
        let trimmed = src[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if trimmed.starts_with("```") {
            let mut body = String::new();
            i += 1;
            while i < src.len() && !src[i].trim().starts_with("```") {
                body.push_str(src[i]);
                body.push('\n');
                i += 1;
            }
            i += 1; // 닫는 펜스
            out.push_str(&format!(
                "<pre class=\"crit-code\">{}</pre>\n",
                escape_html(&body)
            ));
            continue;
        }

        if trimmed == "---" {
            out.push_str("<hr>\n");
            i += 1;
            continue;
        }

        if trimmed.starts_with('#') {
            let level = trimmed.chars().take_while(|c| *c == '#').count();
            let text = trimmed[level..].trim();
            let anchor = heading_anchor(text, &mut fallback_counter);
            // Why +1 하는가: 대시보드가 이미 h1(제목)·h2(도메인 그룹)을 쓰므로 기준서 제목은 그
            //      아래 단계로 내려 문서 개요를 깨지 않게 한다.
            let tag = (level + 1).min(6);
            out.push_str(&format!(
                "<h{tag} id=\"{anchor}\">{}</h{tag}>\n",
                inline_md(text)
            ));
            i += 1;
            continue;
        }

        if trimmed.starts_with('|') {
            let mut rows: Vec<&str> = Vec::new();
            while i < src.len() && src[i].trim().starts_with('|') {
                rows.push(src[i].trim());
                i += 1;
            }
            out.push_str(&html_table(&rows));
            continue;
        }

        if trimmed.starts_with('>') {
            let mut paragraphs: Vec<String> = Vec::new();
            let mut current = String::new();
            while i < src.len() && src[i].trim().starts_with('>') {
                let body = src[i].trim().trim_start_matches('>').trim();
                if body.is_empty() {
                    if !current.is_empty() {
                        paragraphs.push(std::mem::take(&mut current));
                    }
                } else {
                    if !current.is_empty() {
                        current.push(' ');
                    }
                    current.push_str(body);
                }
                i += 1;
            }
            if !current.is_empty() {
                paragraphs.push(current);
            }
            out.push_str("<blockquote class=\"crit-quote\">");
            for paragraph in paragraphs {
                out.push_str(&format!("<p>{}</p>", inline_md(&paragraph)));
            }
            out.push_str("</blockquote>\n");
            continue;
        }

        if is_bullet(trimmed) || is_ordered_item(trimmed) {
            let ordered = is_ordered_item(trimmed);
            let mut items: Vec<String> = Vec::new();
            while i < src.len() {
                let line = src[i].trim();
                if line.is_empty() {
                    break;
                }
                let matches_kind = if ordered {
                    is_ordered_item(line)
                } else {
                    is_bullet(line)
                };
                if matches_kind {
                    items.push(inline_md(strip_list_marker(line)));
                } else if src[i].starts_with("  ") {
                    // 목록 항목의 이어지는 줄 — 항목 안에 붙인다(문단이 새로 생기면 목록이 끊긴다).
                    if let Some(last) = items.last_mut() {
                        last.push(' ');
                        last.push_str(&inline_md(line));
                    }
                } else {
                    break;
                }
                i += 1;
            }
            let tag = if ordered { "ol" } else { "ul" };
            out.push_str(&format!("<{tag} class=\"crit-list\">"));
            for item in items {
                out.push_str(&format!("<li>{item}</li>"));
            }
            out.push_str(&format!("</{tag}>\n"));
            continue;
        }

        // 문단 — 빈 줄이나 다음 블록 시작까지 이어 붙인다.
        let mut paragraph = String::new();
        while i < src.len() {
            let line = src[i].trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with('|')
                || line.starts_with('>')
                || line.starts_with("```")
                || line == "---"
                || is_bullet(line)
                || is_ordered_item(line)
            {
                break;
            }
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(line);
            i += 1;
        }
        out.push_str(&format!("<p>{}</p>\n", inline_md(&paragraph)));
    }

    out
}

/// 절 번호에서 앵커를 파생한다 — `1.2 \`measure\`` → `crit-1-2`, `5. 판정 실행 절차` → `crit-5`.
///
/// Why 번호 기반인가: 카드의 문맥 링크가 "§1.2" 같은 절 번호로 걸리므로, 기준서 절이 늘거나
/// 순서가 바뀌어도 번호만 같으면 링크가 살아 있다(제목 문구 변경에 링크가 깨지지 않는다).
fn heading_anchor(text: &str, fallback_counter: &mut usize) -> String {
    let numbers: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let parts: Vec<&str> = numbers.split('.').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        *fallback_counter += 1;
        return format!("crit-sec-{fallback_counter}");
    }
    format!("crit-{}", parts.join("-"))
}

fn is_bullet(line: &str) -> bool {
    line.starts_with("- ") || line.starts_with("* ")
}

fn is_ordered_item(line: &str) -> bool {
    let digits: String = line.chars().take_while(char::is_ascii_digit).collect();
    !digits.is_empty() && line[digits.len()..].starts_with(". ")
}

fn strip_list_marker(line: &str) -> &str {
    if is_bullet(line) {
        return &line[2..];
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    &line[digits + 2..] // "N. " 접두 제거
}

/// 인라인 마크다운 — 코드 스팬과 굵게만 지원한다.
///
/// Why 굵게를 **상태 플래그**로 다루는가: 기준서에는 굵게가 코드 스팬을 가로지르는 표기가 있다
/// (`**신규 항목을 만들지 않고 `fail_if` 를 확장**`). 코드 스팬을 먼저 잘라 조각별로 굵게를
/// 맞추면 조각마다 `**` 가 홀수 개가 되어 표식이 그대로 남는다.
/// 짝 없는 `**` 는 [`criteria_html_has_no_unconverted_markdown`] 이 잡도록 **리터럴로 되돌린다**
/// (조용히 삼키면 잘못된 강조가 문서에 남는다).
fn inline_md(text: &str) -> String {
    let mut out = String::new();
    let mut bold_open = false;
    for (index, part) in text.split('`').enumerate() {
        if index % 2 == 1 {
            out.push_str("<code>");
            out.push_str(&escape_html(part));
            out.push_str("</code>");
            continue;
        }
        let mut rest = part;
        while let Some(position) = rest.find("**") {
            out.push_str(&escape_html(&rest[..position]));
            if bold_open {
                out.push_str("</strong>");
            } else {
                out.push_str("<strong>");
            }
            bold_open = !bold_open;
            rest = &rest[position + 2..];
        }
        out.push_str(&escape_html(rest));
    }
    if bold_open {
        out.push_str("**"); // 짝 없는 표식 — 남겨서 검사가 실패하게 한다
    }
    out
}

/// 마크다운 표 → `<table class="grid">`. 둘째 줄은 정렬 구분자라 건너뛴다.
fn html_table(rows: &[&str]) -> String {
    let cells = |row: &str| -> Vec<String> {
        row.trim()
            .trim_start_matches('|')
            .trim_end_matches('|')
            .split('|')
            .map(|cell| inline_md(cell.trim()))
            .collect()
    };
    let mut out = String::from("<table class=\"grid crit-table\"><thead><tr>");
    if let Some(header) = rows.first() {
        for cell in cells(header) {
            out.push_str(&format!("<th>{cell}</th>"));
        }
    }
    out.push_str("</tr></thead><tbody>");
    for row in rows.iter().skip(2) {
        out.push_str("<tr>");
        for cell in cells(row) {
            out.push_str(&format!("<td>{cell}</td>"));
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table>\n");
    out
}

fn escape_html(text: &str) -> String {
    // Why 조각을 이어 붙이는가: 이 파일은 편집 과정에서 HTML 엔티티 문자열이 문자로 디코드되므로
    //      `&` 를 소스에 직접 쓰면 `&` 로 되돌아가 무효 치환이 된다(clippy `no_effect_replace`
    //      가 그 상태를 잡았다). 엔티티를 조각으로 조립해 디코드의 표적을 없앤다.
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => {
                out.push('&');
                out.push_str("amp;");
            }
            '<' => {
                out.push('&');
                out.push_str("lt;");
            }
            '>' => {
                out.push('&');
                out.push_str("gt;");
            }
            _ => out.push(ch),
        }
    }
    out
}

/// 이스케이프가 **실제로 이스케이프하는지** 확인한다 — 무효 치환으로 되돌아가면 기준서 본문의
/// `<`·`&` 가 그대로 HTML 로 새어 나간다(clippy `no_effect_replace` 가 잡았던 회귀).
#[test]
fn escape_html_escapes_markup() {
    let escaped = escape_html("a < b & c > d");
    assert!(
        !escaped.contains('<') && !escaped.contains('>'),
        "escape_html 이 꺾쇠를 이스케이프하지 않았다: {escaped}"
    );
    let amp_entity = format!("&{}amp;", "");
    assert!(
        escaped.contains(&amp_entity),
        "escape_html 이 앰퍼샌드를 이스케이프하지 않았다: {escaped}"
    );
}

/// **검사 6 — 기준서 참조 앵커.** 카드가 링크하는 절이 기준서 HTML 에 실제로 있어야 한다.
///
/// Why 별도 검사인가: 앵커가 사라지면 링크를 눌러도 아무 일도 일어나지 않는다 — 조용히 죽은
/// 링크가 남는다. 기준서 절 번호가 바뀌면 이 검사가 먼저 실패한다.
#[test]
fn linked_criteria_anchors_exist_in_criteria_html() {
    let html = criteria_html(CRITERIA_MD);
    for anchor in LINKED_CRITERIA_ANCHORS {
        assert!(
            html.contains(&format!("id=\"{anchor}\"")),
            "기준서 HTML 에 앵커 '{anchor}' 가 없다 — 카드의 문맥 링크가 죽는다(기준서 절 번호를 확인하라)"
        );
    }
}

/// 변환기가 **지원 밖 문법을 조용히 흘리지 않는다** — 변환 후에도 마크다운 표식이 남으면 실패.
#[test]
fn criteria_html_has_no_unconverted_markdown() {
    let html = criteria_html(CRITERIA_MD);
    assert!(
        !html.contains("**"),
        "변환되지 않은 굵게 표식(**)이 남았다 — 기준서에 변환기가 모르는 문법이 들어왔다"
    );
    assert!(
        !html.lines().any(|line| line.trim_start().starts_with('|')),
        "변환되지 않은 표 행이 남았다 — 표 문법이 바뀌었는지 확인하라"
    );
    assert!(!html.contains("```"), "변환되지 않은 코드 펜스가 남았다");
    assert!(
        html.matches("<h").count() >= 10,
        "기준서 제목이 충분히 변환되지 않았다(현재 {}개) — 절이 사라지면 앵커도 사라진다",
        html.matches("<h").count()
    );
}

/// 템플릿은 기준서 **내용**을 담지 않는다 — 참조는 생성 시점 주입으로만 이뤄진다(원칙 1).
#[test]
fn template_carries_no_criteria_prose() {
    for probe in [
        "판정 실행 절차",
        "표본 축소 금지",
        "증거 요건",
        "어휘 (닫힌 집합)",
    ] {
        assert!(
            !TEMPLATE.contains(probe),
            "템플릿이 기준서 문구 '{probe}' 를 직접 담고 있다 — 기준서 내용은 주입으로만 들어와야 한다"
        );
    }
}
