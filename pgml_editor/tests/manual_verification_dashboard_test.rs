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
/// 표현(셸·CSS·JS) 정본 — 항목 데이터는 0건이어야 한다.
const TEMPLATE: &str = include_str!("../../plans/manual_verification_dashboard.template.html");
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
fn payload_from_ledger(ledger_json: &str) -> String {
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
fn render_dashboard(ledger_json: &str, template: &str) -> String {
    let token_count = template.matches(PAYLOAD_TOKEN).count();
    assert_eq!(
        token_count, 1,
        "템플릿의 데이터 주입 지점이 정확히 1개여야 한다(현재 {token_count}개) — \
         주입이 빠지면 대시보드가 빈 화면이 된다"
    );
    template.replace(PAYLOAD_TOKEN, &payload_from_ledger(ledger_json))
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
    let rendered = render_dashboard(LEDGER_JSON, TEMPLATE);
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
    let rendered = render_dashboard(LEDGER_JSON, TEMPLATE);
    let path = dashboard_path();
    fs::write(&path, &rendered)
        .unwrap_or_else(|e| panic!("대시보드 쓰기 실패({}): {e}", path.display()));

    let ledger: Value = serde_json::from_str(LEDGER_JSON).expect("대장 JSON 파싱 실패");
    let n_items = ledger["items"].as_array().map(|a| a.len()).unwrap_or(0);
    let n_domains = ledger["domains"].as_array().map(|a| a.len()).unwrap_or(0);
    println!(
        "generated {} — {} bytes · items={} · domains={}",
        path.display(),
        rendered.len(),
        n_items,
        n_domains
    );
}
