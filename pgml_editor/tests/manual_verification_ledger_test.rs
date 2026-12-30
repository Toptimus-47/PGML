//! 검사 대장 드리프트 검사 — 설계 §7 의 기계 검사 5종 중 **1·2·3·5**.
//!
//! | 검사 | 테스트 |
//! |---|---|
//! | 1 스키마 적합성 | [`check1_schema_conformance`] |
//! | 2 `legacy` 전역 유일 | [`check2_legacy_ids_globally_unique`] |
//! | 3 역방향 커버리지 | [`check3_source_coverage_matches_gaps`] |
//! | 4 대시보드 == 대장 | `manual_verification_dashboard_test.rs` 의 `dashboard_is_regenerated_from_ledger` |
//! | 5 어휘 고정 | [`check5_vocabulary_is_closed_set`] |
//!
//! 검사 4 는 `S9A-5` 가 이미 커버했으므로 여기서 다시 구현하지 않는다 — 같은 검사를 두 파일에
//! 두면 어느 쪽이 정본인지 갈린다(설계 원칙 1: 항목은 한 번만 쓴다).
//!
//! # 왜 스키마 파일을 읽어서 검증하는가 (검사 1)
//!
//! 형식 계약의 정본은 `plans/manual_verification_ledger.schema.json` 이다. 필수 필드·어휘·패턴을
//! Rust 쪽에 다시 적으면 정의가 두 곳이 되고 한쪽만 고치는 드리프트가 난다(`S9A-5` 결정과 같은
//! 이유). 그래서 스키마를 읽어 **스키마가 선언한 키워드만** 검사하는 미니 검증기를 돌린다.
//! 스키마에 검사기가 모르는 검증 키워드가 등장하면 조용히 통과시키지 않고 panic 한다 — 검사기가
//! 스키마를 못 따라간 상태를 "위반 0" 으로 보고하지 않기 위해서다.
//!
//! # 왜 기준서를 읽어서 어휘를 얻는가 (검사 5)
//!
//! 어휘의 정본은 `plans/manual_verification_criteria.md` §1 이다(설계 §7: criteria.md → 검사 5).
//! 같은 목록을 Rust 상수로 다시 적으면 두 정본이 갈린다.
//!
//! ```text
//! cargo test -p pgml_editor --test manual_verification_ledger_test -- --nocapture
//! ```

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// 항목 사실 정본 — 컴파일 시점 고정(대장을 고치면 rustc 가 재컴파일한다).
const LEDGER_JSON: &str = include_str!("../../plans/manual_verification_ledger.json");
/// 형식 계약 정본 — 컴파일 시점 고정.
const SCHEMA_JSON: &str = include_str!("../../plans/manual_verification_ledger.schema.json");
/// 어휘 정본 — 컴파일 시점 고정.
const CRITERIA_MD: &str = include_str!("../../plans/manual_verification_criteria.md");

/// Sprint 4 시나리오 스위트 크기 `(스위트 번호, 항목 수)` — 설계 §1 실측 표.
///
/// 왜 상수인가: 원본 `Documents/Sprint4_GUI_Test_Scenarios.md` 는 저장소 미수록(로컬 전용)이라
/// 테스트가 읽을 수 없다. 수치는 설계 §1 이 "실측" 으로 고정했고(TS 47 = 13+4+5+8+7+4+6)
/// 해당 스프린트는 종료됐으므로 스위트가 자라지 않는다.
const TS_SUITE_SIZES: &[(u32, u32)] = &[(1, 13), (2, 4), (3, 5), (4, 8), (5, 7), (6, 4), (7, 6)];

/// 대시보드 v1 그룹 크기 `(그룹 서수, 항목 수)` — 설계 §1 실측(31 = 5+6+3+5+4+5+3).
///
/// `V{n}-{m}` 의 `n` 은 그룹 서수이고 `S9A-2` 가 도메인으로 1:1 이관했다(설계 §3.3).
const V1_GROUP_SIZES: &[(u32, u32)] = &[(1, 5), (2, 6), (3, 3), (4, 5), (5, 4), (6, 5), (7, 3)];

fn str_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn ledger() -> Value {
    serde_json::from_str(LEDGER_JSON).unwrap_or_else(|e| panic!("대장 JSON 파싱 실패: {e}"))
}

fn items_of(ledger: &Value) -> &[Value] {
    ledger
        .get("items")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

// ---------------------------------------------------------------------------
// 검사 1 — 스키마 적합성
// ---------------------------------------------------------------------------

/// **검사 1 — 스키마 적합성** + `id` 중복(설계 §7 실패 조건 3종).
#[test]
fn check1_schema_conformance() {
    let ledger = ledger();
    let problems = validate_against_schema(&ledger);
    assert!(
        problems.is_empty(),
        "검사 1 실패 — 스키마 위반 {}건:\n  - {}",
        problems.len(),
        problems.join("\n  - ")
    );

    // 설계 §7 검사 1 의 실패 조건에 `id` 중복이 포함된다(스키마의 uniqueItems 로는 표현되지 않는다).
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut duplicates: Vec<&str> = Vec::new();
    for item in items_of(&ledger) {
        let id = str_field(item, "id");
        if !seen.insert(id) {
            duplicates.push(id);
        }
    }
    assert!(
        duplicates.is_empty(),
        "검사 1 실패 — id 중복 {}건: {duplicates:?}",
        duplicates.len()
    );

    println!(
        "검사 1 PASS — 스키마 위반 0 · id 중복 0 · 항목 {}건",
        items_of(&ledger).len()
    );
}

/// 검사 1 의 검증기가 **실제로 위반을 잡는지** 확인한다 — 항상 빈 목록을 돌려주는 검증기는
/// 검사가 아니다. 대장 사본에 위반을 주입해 각각이 보고되는지 본다(실제 대장은 건드리지 않는다).
#[test]
fn schema_validator_catches_injected_violations() {
    let base = ledger();
    assert!(
        validate_against_schema(&base).is_empty(),
        "기준선 대장이 이미 스키마 위반 상태다 — 주입 검사가 무의미해진다"
    );

    type Mutation = (&'static str, fn(&mut Value));
    let mutations: &[Mutation] = &[
        ("필수 필드 누락(expect)", |l| {
            l["items"][0]
                .as_object_mut()
                .expect("items[0] 객체")
                .remove("expect");
        }),
        ("허용되지 않은 키", |l| {
            l["items"][0]["bogus_key"] = Value::String("x".to_string());
        }),
        ("enum 위반(risk)", |l| {
            l["items"][0]["risk"] = Value::String("maybe".to_string());
        }),
        ("pattern 위반(id)", |l| {
            l["items"][0]["id"] = Value::String("MV-ED-1".to_string());
        }),
        ("type 위반(steps)", |l| {
            l["items"][0]["steps"] = Value::String("한 줄".to_string());
        }),
        ("gaps 필수 필드 누락", |l| {
            l["gaps"] = serde_json::json!([{ "source": "TS-1" }]);
        }),
        ("schema_version const 위반", |l| {
            l["schema_version"] = serde_json::json!(3);
        }),
    ];

    for (label, mutate) in mutations {
        let mut mutated = base.clone();
        mutate(&mut mutated);
        let problems = validate_against_schema(&mutated);
        assert!(!problems.is_empty(), "주입한 위반을 잡지 못했다: {label}");
        println!("주입 검출 — {label}: {}", problems[0]);
    }
}

/// 스키마를 읽어 인스턴스를 검증하고 위반 목록을 돌려준다.
fn validate_against_schema(instance: &Value) -> Vec<String> {
    let schema: Value =
        serde_json::from_str(SCHEMA_JSON).unwrap_or_else(|e| panic!("스키마 JSON 파싱 실패: {e}"));
    let mut problems = Vec::new();
    validate_node(instance, &schema, &schema, "ledger", &mut problems);
    problems
}

/// 스키마 노드 1개를 인스턴스에 적용한다.
///
/// 지원 키워드는 이 스키마가 실제로 쓰는 것만이다. 모르는 검증 키워드를 만나면 panic — 조용히
/// 무시하면 "검사기가 스키마를 못 따라간 상태" 가 위반 0 으로 보고된다.
fn validate_node(
    instance: &Value,
    schema_root: &Value,
    schema: &Value,
    path: &str,
    problems: &mut Vec<String>,
) {
    let Some(keywords) = schema.as_object() else {
        panic!("스키마 노드가 객체가 아니다({path}) — 스키마 형식 확인");
    };

    if let Some(reference) = keywords.get("$ref").and_then(Value::as_str) {
        let siblings: Vec<&str> = keywords
            .keys()
            .map(String::as_str)
            .filter(|k| !matches!(*k, "$ref" | "title" | "description"))
            .collect();
        assert!(
            siblings.is_empty(),
            "$ref 와 함께 쓴 키워드는 미지원({path}): {siblings:?}"
        );
        validate_node(
            instance,
            schema_root,
            resolve_ref(schema_root, reference),
            path,
            problems,
        );
        return;
    }

    for (keyword, constraint) in keywords {
        match keyword.as_str() {
            // 메타 키워드 — 판정에 쓰지 않는다.
            "$schema" | "title" | "description" | "$defs" => {}
            "type" => check_type(instance, constraint, path, problems),
            "const" => {
                if instance != constraint {
                    problems.push(format!(
                        "{path}: const 위반 — 기대 {constraint}, 실측 {instance}"
                    ));
                }
            }
            "enum" => {
                let allowed = constraint
                    .as_array()
                    .unwrap_or_else(|| panic!("enum 은 배열({path})"));
                if !allowed.contains(instance) {
                    problems.push(format!(
                        "{path}: enum 위반 — 실측 {instance} 가 {allowed:?} 밖이다"
                    ));
                }
            }
            "pattern" => {
                let Some(text) = instance.as_str() else {
                    continue; // 타입 위반은 `type` 이 이미 기록한다
                };
                let pattern = constraint
                    .as_str()
                    .unwrap_or_else(|| panic!("pattern 은 문자열({path})"));
                if !matches_pattern(pattern, text) {
                    problems.push(format!(
                        "{path}: pattern 위반 — '{text}' 가 '{pattern}' 와 맞지 않는다"
                    ));
                }
            }
            "minLength" => {
                let Some(text) = instance.as_str() else {
                    continue;
                };
                let min = u64_of(constraint, path, "minLength");
                if (text.chars().count() as u64) < min {
                    problems.push(format!(
                        "{path}: minLength 위반 — {}자 < {min}",
                        text.chars().count()
                    ));
                }
            }
            "minItems" => {
                let Some(array) = instance.as_array() else {
                    continue;
                };
                let min = u64_of(constraint, path, "minItems") as usize;
                if array.len() < min {
                    problems.push(format!("{path}: minItems 위반 — {}개 < {min}", array.len()));
                }
            }
            "uniqueItems" => {
                if constraint.as_bool() != Some(true) {
                    continue;
                }
                let Some(array) = instance.as_array() else {
                    continue;
                };
                let mut seen: Vec<String> = Vec::with_capacity(array.len());
                for child in array {
                    let key = serde_json::to_string(child).expect("Value 직렬화 실패");
                    if seen.contains(&key) {
                        problems.push(format!("{path}: uniqueItems 위반 — 중복 원소 {key}"));
                    } else {
                        seen.push(key);
                    }
                }
            }
            "minimum" => {
                let Some(number) = instance.as_f64() else {
                    continue;
                };
                let min = constraint
                    .as_f64()
                    .unwrap_or_else(|| panic!("minimum 은 숫자({path})"));
                if number < min {
                    problems.push(format!("{path}: minimum 위반 — {number} < {min}"));
                }
            }
            "required" => {
                let Some(map) = instance.as_object() else {
                    continue;
                };
                let required = constraint
                    .as_array()
                    .unwrap_or_else(|| panic!("required 는 배열({path})"));
                for key in required.iter().filter_map(Value::as_str) {
                    if !map.contains_key(key) {
                        problems.push(format!("{path}: 필수 필드 누락 '{key}'"));
                    }
                }
            }
            "properties" => {
                let Some(map) = instance.as_object() else {
                    continue;
                };
                let properties = constraint
                    .as_object()
                    .unwrap_or_else(|| panic!("properties 는 객체({path})"));
                for (key, subschema) in properties {
                    if let Some(child) = map.get(key) {
                        validate_node(
                            child,
                            schema_root,
                            subschema,
                            &format!("{path}/{key}"),
                            problems,
                        );
                    }
                }
            }
            "additionalProperties" => {
                let allowed = constraint.as_bool().unwrap_or_else(|| {
                    panic!(
                        "additionalProperties 는 bool 만 지원한다({path}) — 스키마 형태는 미지원"
                    )
                });
                if allowed {
                    continue;
                }
                let Some(map) = instance.as_object() else {
                    continue;
                };
                let declared = keywords
                    .get("properties")
                    .and_then(Value::as_object)
                    .unwrap_or_else(|| {
                        panic!("additionalProperties: false 인데 properties 가 없다({path})")
                    });
                for key in map.keys() {
                    if !declared.contains_key(key) {
                        problems.push(format!(
                            "{path}: 허용되지 않은 키 '{key}' (additionalProperties: false)"
                        ));
                    }
                }
            }
            "items" => {
                let Some(array) = instance.as_array() else {
                    continue;
                };
                for (index, child) in array.iter().enumerate() {
                    validate_node(
                        child,
                        schema_root,
                        constraint,
                        &format!("{path}[{index}]"),
                        problems,
                    );
                }
            }
            other => panic!(
                "검사기가 모르는 스키마 키워드 '{other}'({path}) — 검사기가 스키마를 못 따라갔다. \
                 이 키워드의 검사를 구현한 뒤 신뢰하라"
            ),
        }
    }
}

fn u64_of(constraint: &Value, path: &str, keyword: &str) -> u64 {
    constraint
        .as_u64()
        .unwrap_or_else(|| panic!("{keyword} 는 0 이상 정수({path})"))
}

fn resolve_ref<'a>(schema_root: &'a Value, reference: &str) -> &'a Value {
    let pointer = reference
        .strip_prefix('#')
        .unwrap_or_else(|| panic!("외부 $ref 는 미지원: {reference}"));
    schema_root
        .pointer(pointer)
        .unwrap_or_else(|| panic!("$ref 대상을 찾지 못했다: {reference}"))
}

fn check_type(instance: &Value, constraint: &Value, path: &str, problems: &mut Vec<String>) {
    let expected = constraint
        .as_str()
        .unwrap_or_else(|| panic!("type 은 문자열({path})"));
    let ok = match expected {
        "object" => instance.is_object(),
        "array" => instance.is_array(),
        "string" => instance.is_string(),
        "integer" => instance.is_i64() || instance.is_u64(),
        "number" => instance.is_number(),
        "boolean" => instance.is_boolean(),
        "null" => instance.is_null(),
        other => panic!("검사기가 모르는 type '{other}'({path})"),
    };
    if !ok {
        problems.push(format!(
            "{path}: type 위반 — 기대 {expected}, 실측 {}",
            kind_of(instance)
        ));
    }
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

// --- 미니 정규식 (스키마의 `pattern` 전용) ---------------------------------

/// `pattern` 검사에 쓰는 최소 정규식 매처.
///
/// 왜 직접 구현하는가: 기본 의존성에 정규식 엔진이 없고, 검사 하나 때문에 의존성을 늘리지 않는다.
/// 지원 범위는 이 스키마가 실제로 쓰는 `^...$` + 그룹 교대(`(A|B)`) + 문자 클래스(`[0-9]`) +
/// 정확 수량자(`{n}`) 뿐이다. 범위 밖 문법이 스키마에 등장하면 panic 하므로, 패턴이 복잡해진 날
/// "검사가 조용히 통과" 하지 않고 실패한다.
fn matches_pattern(pattern: &str, text: &str) -> bool {
    let nodes = parse_pattern(pattern);
    let chars: Vec<char> = text.chars().collect();
    let mut positions: BTreeSet<usize> = BTreeSet::from([0usize]);
    for node in &nodes {
        positions = apply_matcher(node, &chars, &positions);
        if positions.is_empty() {
            return false;
        }
    }
    positions.contains(&chars.len())
}

#[derive(Debug)]
enum Matcher {
    Literal(char),
    Class(Vec<(char, char)>),
    Group(Vec<Vec<Matcher>>),
    Exact(Box<Matcher>, usize),
}

fn parse_pattern(pattern: &str) -> Vec<Matcher> {
    let chars: Vec<char> = pattern.chars().collect();
    assert!(
        chars.len() >= 2 && chars[0] == '^' && chars[chars.len() - 1] == '$',
        "미지원 패턴 — '^...$' 전체 일치만 지원한다: {pattern}"
    );
    let body = &chars[1..chars.len() - 1];
    let (nodes, consumed) = parse_sequence(body, 0);
    assert_eq!(
        consumed,
        body.len(),
        "패턴 파싱이 끝까지 소비하지 않았다: {pattern}"
    );
    nodes
}

fn parse_sequence(src: &[char], mut index: usize) -> (Vec<Matcher>, usize) {
    let mut nodes = Vec::new();
    while index < src.len() {
        let ch = src[index];
        match ch {
            ')' | '|' => break,
            '(' => {
                let (alternatives, next) = parse_group(src, index + 1);
                index = next;
                assert!(
                    index >= src.len() || src[index] != '{',
                    "그룹 수량자({{n}})는 미지원 — 스키마 패턴을 단순화하라"
                );
                nodes.push(Matcher::Group(alternatives));
            }
            '[' => {
                let (ranges, next) = parse_class(src, index + 1);
                index = next;
                let class = Matcher::Class(ranges);
                if index < src.len() && src[index] == '{' {
                    let (count, next) = parse_exact_count(src, index + 1);
                    index = next;
                    nodes.push(Matcher::Exact(Box::new(class), count));
                } else {
                    nodes.push(class);
                }
            }
            '{' => panic!("수량자 앞에 대상이 없다: {ch}"),
            _ => {
                index += 1;
                let literal = Matcher::Literal(ch);
                if index < src.len() && src[index] == '{' {
                    let (count, next) = parse_exact_count(src, index + 1);
                    index = next;
                    nodes.push(Matcher::Exact(Box::new(literal), count));
                } else {
                    nodes.push(literal);
                }
            }
        }
    }
    (nodes, index)
}

/// 그룹 `(...)` 을 교대 목록으로 파싱한다.
fn parse_group(src: &[char], mut index: usize) -> (Vec<Vec<Matcher>>, usize) {
    let mut alternatives: Vec<Vec<Matcher>> = Vec::new();
    loop {
        let (nodes, next) = parse_sequence(src, index);
        index = next;
        assert!(index < src.len(), "그룹이 닫히지 않았다");
        match src[index] {
            '|' => {
                alternatives.push(nodes);
                index += 1;
            }
            ')' => {
                alternatives.push(nodes);
                return (alternatives, index + 1);
            }
            other => panic!("그룹 안의 예상 밖 문자 '{other}'"),
        }
    }
}

/// 문자 클래스 `[...]` — 범위(`a-z`)와 단일 문자만 지원한다.
fn parse_class(src: &[char], mut index: usize) -> (Vec<(char, char)>, usize) {
    let mut ranges: Vec<(char, char)> = Vec::new();
    while index < src.len() {
        let ch = src[index];
        if ch == ']' {
            assert!(!ranges.is_empty(), "빈 문자 클래스 `[]` 는 미지원");
            return (ranges, index + 1);
        }
        if src.get(index + 1) == Some(&'-') && src.get(index + 2).is_some_and(|c| *c != ']') {
            let high = src[index + 2];
            assert!(ch <= high, "문자 클래스 범위가 뒤집혔다: {ch}-{high}");
            ranges.push((ch, high));
            index += 3;
        } else {
            ranges.push((ch, ch));
            index += 1;
        }
    }
    panic!("문자 클래스가 닫히지 않았다");
}

fn parse_exact_count(src: &[char], mut index: usize) -> (usize, usize) {
    let mut digits = String::new();
    while index < src.len() && src[index].is_ascii_digit() {
        digits.push(src[index]);
        index += 1;
    }
    assert!(
        index < src.len() && src[index] == '}',
        "수량자는 `{{n}}` 형태만 지원한다"
    );
    let count: usize = digits
        .parse()
        .unwrap_or_else(|e| panic!("수량자 숫자 파싱 실패: {e}"));
    (count, index + 1)
}

fn apply_matcher(node: &Matcher, chars: &[char], positions: &BTreeSet<usize>) -> BTreeSet<usize> {
    match node {
        Matcher::Literal(expected) => positions
            .iter()
            .filter(|&&p| chars.get(p) == Some(expected))
            .map(|&p| p + 1)
            .collect(),
        Matcher::Class(ranges) => positions
            .iter()
            .filter(|&&p| {
                chars
                    .get(p)
                    .is_some_and(|ch| ranges.iter().any(|(low, high)| ch >= low && ch <= high))
            })
            .map(|&p| p + 1)
            .collect(),
        Matcher::Group(alternatives) => alternatives
            .iter()
            .flat_map(|alternative| apply_sequence(alternative, chars, positions))
            .collect(),
        Matcher::Exact(inner, count) => {
            let mut current = positions.clone();
            for _ in 0..*count {
                current = apply_matcher(inner, chars, &current);
                if current.is_empty() {
                    break;
                }
            }
            current
        }
    }
}

fn apply_sequence(
    nodes: &[Matcher],
    chars: &[char],
    positions: &BTreeSet<usize>,
) -> BTreeSet<usize> {
    let mut current = positions.clone();
    for node in nodes {
        current = apply_matcher(node, chars, &current);
        if current.is_empty() {
            break;
        }
    }
    current
}

/// 매처 자체가 "거부할 줄 아는지" 확인한다 — 항상 true 를 돌려주는 검사기는 검사가 아니다.
#[test]
fn id_pattern_matcher_rejects_violations() {
    let schema: Value = serde_json::from_str(SCHEMA_JSON).expect("스키마 JSON 파싱 실패");
    let pattern = schema
        .pointer("/$defs/item/properties/id/pattern")
        .and_then(Value::as_str)
        .expect("스키마에 id pattern 이 없다 — 스키마 구조가 바뀌었다");

    assert!(matches_pattern(pattern, "MV-ED-01"), "정상 ID 를 거부했다");
    assert!(matches_pattern(pattern, "MV-MS-03"), "정상 ID 를 거부했다");
    assert!(
        !matches_pattern(pattern, "MV-ED-1"),
        "두 자리 번호가 아닌 ID 를 통과시켰다"
    );
    assert!(
        !matches_pattern(pattern, "MV-XX-01"),
        "없는 도메인 코드를 통과시켰다"
    );
    assert!(
        !matches_pattern(pattern, "ED-01"),
        "접두 없는 ID 를 통과시켰다"
    );
    assert!(
        !matches_pattern(pattern, "MV-ED-011"),
        "세 자리 번호를 통과시켰다"
    );
}

// ---------------------------------------------------------------------------
// 검사 2 — legacy 전역 유일
// ---------------------------------------------------------------------------

/// **검사 2 — `legacy` 전역 유일.** 같은 구 ID 가 두 레코드에 매핑되면 어느 판정이 이력인지
/// 알 수 없다(설계 §3.3).
#[test]
fn check2_legacy_ids_globally_unique() {
    let ledger = ledger();
    let mut owner: BTreeMap<String, String> = BTreeMap::new();
    let mut duplicates: Vec<String> = Vec::new();

    for item in items_of(&ledger) {
        let id = str_field(item, "id");
        let Some(legacy) = item.get("legacy").and_then(Value::as_array) else {
            continue;
        };
        for old in legacy.iter().filter_map(Value::as_str) {
            if let Some(previous) = owner.insert(old.to_string(), id.to_string()) {
                duplicates.push(format!("'{old}' → {previous} · {id}"));
            }
        }
    }

    assert!(
        duplicates.is_empty(),
        "검사 2 실패 — legacy 전역 유일 위반 {}건:\n  - {}",
        duplicates.len(),
        duplicates.join("\n  - ")
    );

    println!("검사 2 PASS — legacy 중복 0 · 전역 유일 {}개", owner.len());
}

// ---------------------------------------------------------------------------
// 검사 3 — 역방향 커버리지
// ---------------------------------------------------------------------------

/// **검사 3 — 역방향 커버리지.** 매핑되지 않은 출처 항목은 `gaps` 에 명시되어야만 존재할 수
/// 있다(설계 §6.2). 명시되지 않은 결손은 검사 실패다.
#[test]
fn check3_source_coverage_matches_gaps() {
    let ledger = ledger();
    let name = |v: &Value, key: &str| str_field(v, key).to_string();

    let legacy: BTreeSet<String> = items_of(&ledger)
        .iter()
        .filter_map(|item| item.get("legacy").and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();

    // gaps: source → missing 합계
    let mut gaps: BTreeMap<String, usize> = BTreeMap::new();
    for gap in ledger
        .get("gaps")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
    {
        let missing = gap.get("missing").and_then(Value::as_u64).unwrap_or(0) as usize;
        *gaps.entry(name(gap, "source")).or_insert(0) += missing;
    }

    let ts_total: u32 = TS_SUITE_SIZES.iter().map(|(_, size)| size).sum();
    let v_total: u32 = V1_GROUP_SIZES.iter().map(|(_, size)| size).sum();
    assert_eq!(ts_total, 47, "TS 스위트 크기 합이 47 이어야 한다(설계 §1)");
    assert_eq!(
        v_total, 31,
        "대시보드 v1 그룹 크기 합이 31 이어야 한다(설계 §1)"
    );

    let mut undeclared: Vec<String> = Vec::new();
    let mut mismatched: Vec<String> = Vec::new();
    let mut checked = 0usize;

    let mut check_source = |source: String, ids: Vec<String>| {
        let missing: Vec<String> = ids
            .iter()
            .filter(|id| !legacy.contains(*id))
            .cloned()
            .collect();
        let declared = gaps.get(&source).copied().unwrap_or(0);
        checked += ids.len();
        if missing.is_empty() && declared == 0 {
            return;
        }
        if missing.is_empty() {
            mismatched.push(format!(
                "{source}: 미매핑 0 인데 gaps 가 {declared} 를 선언했다(과대 계상)"
            ));
        } else if declared == 0 {
            undeclared.push(format!(
                "{source}: 미매핑 {}건이 gaps 에 없다 — {missing:?}",
                missing.len()
            ));
        } else if missing.len() != declared {
            mismatched.push(format!(
                "{source}: 미매핑 {} vs gaps 선언 {declared}",
                missing.len()
            ));
        }
    };

    for (suite, size) in TS_SUITE_SIZES {
        let ids = (1..=*size).map(|n| format!("TS-{suite}-{n}")).collect();
        check_source(format!("TS-{suite}"), ids);
    }
    for (group, size) in V1_GROUP_SIZES {
        let ids = (1..=*size).map(|n| format!("V{group}-{n}")).collect();
        check_source(format!("V{group}"), ids);
    }

    assert!(
        undeclared.is_empty(),
        "검사 3 실패 — gaps 에 명시되지 않은 결손 {}건(설계 §6.2: 명시되지 않은 결손은 검사 실패):\n  - {}",
        undeclared.len(),
        undeclared.join("\n  - ")
    );
    assert!(
        mismatched.is_empty(),
        "검사 3 실패 — gaps 수치 불일치 {}건:\n  - {}",
        mismatched.len(),
        mismatched.join("\n  - ")
    );

    println!(
        "검사 3 PASS — 출처 항목 {checked}개(TS {ts_total} + V {v_total}) · 미매핑 0 · gaps {}건",
        gaps.values().sum::<usize>()
    );
}

// ---------------------------------------------------------------------------
// 검사 5 — 어휘 고정
// ---------------------------------------------------------------------------

/// **검사 5 — 어휘 고정.** `risk`·`measure`·`status` 는 기준서 §1 의 닫힌 집합 밖 값을 쓰지
/// 않는다(설계 §7).
#[test]
fn check5_vocabulary_is_closed_set() {
    let allowed = vocabulary_from_criteria();
    let ledger = ledger();

    for field in ["risk", "measure", "status"] {
        assert!(
            allowed.get(field).is_some_and(|set| !set.is_empty()),
            "기준서 §1 에서 '{field}' 어휘를 읽지 못했다 — `plans/manual_verification_criteria.md` \
             §1 의 표 구조가 바뀌었는지 확인하라(검사기가 어휘를 못 읽으면 위반 0 은 거짓이다)"
        );
    }

    let mut violations: Vec<String> = Vec::new();
    let mut distribution: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();

    for item in items_of(&ledger) {
        let id = str_field(item, "id");
        for field in ["risk", "measure", "status"] {
            let value = str_field(item, field);
            let mut allowed_set = allowed.get(field).expect("위에서 존재 확인").clone();
            if !allowed_set.remove(value) {
                violations.push(format!(
                    "{id}: {field}=\"{value}\" 는 기준서 §1 어휘 밖이다(허용: {allowed_set:?})"
                ));
            }
            *distribution
                .entry(field)
                .or_default()
                .entry(value.to_string())
                .or_insert(0) += 1;
        }
    }

    assert!(
        violations.is_empty(),
        "검사 5 실패 — 어휘 위반 {}건:\n  - {}",
        violations.len(),
        violations.join("\n  - ")
    );

    for (field, counts) in &distribution {
        println!("검사 5 PASS — {field} {counts:?}");
    }
}

/// 기준서 §1 의 어휘 표에서 닫힌 집합을 읽는다.
///
/// 왜 파싱인가: 어휘 정본은 `plans/manual_verification_criteria.md` 다(설계 §7: criteria.md →
/// 검사 5). 같은 목록을 Rust 상수로 다시 적으면 한쪽만 고치는 드리프트가 난다.
/// `### 1.4 실측 분포` 처럼 백틱 값이 없는 절은 어휘 표가 아니므로 제외된다.
fn vocabulary_from_criteria() -> BTreeMap<String, BTreeSet<String>> {
    let mut vocabulary: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut current: Option<String> = None;

    for line in CRITERIA_MD.lines() {
        let trimmed = line.trim();

        if let Some(rest) = trimmed.strip_prefix("### 1.") {
            current = rest
                .split('`')
                .nth(1)
                .map(str::to_string)
                .filter(|field| matches!(field.as_str(), "risk" | "measure" | "status"));
            if let Some(field) = &current {
                vocabulary.entry(field.clone()).or_default();
            }
            continue;
        }
        if trimmed.starts_with("## ") || trimmed.starts_with("### ") {
            current = None;
            continue;
        }

        let Some(field) = current.as_deref() else {
            continue;
        };
        let Some(row) = trimmed.strip_prefix('|') else {
            continue;
        };
        let first_cell = row.split('|').next().unwrap_or("").trim();
        let Some(value) = first_cell
            .strip_prefix('`')
            .and_then(|s| s.split('`').next())
        else {
            continue;
        };
        if !value.is_empty() {
            vocabulary
                .entry(field.to_string())
                .or_default()
                .insert(value.to_string());
        }
    }

    vocabulary
}

/// 기준서 파싱이 실제로 값을 읽는지 확인한다 — 파서가 0건을 돌려주면 검사 5 가 무의미해진다.
#[test]
fn criteria_vocabulary_parser_reads_known_values() {
    let vocabulary = vocabulary_from_criteria();
    let risk = vocabulary.get("risk").cloned().unwrap_or_default();
    let measure = vocabulary.get("measure").cloned().unwrap_or_default();
    let status = vocabulary.get("status").cloned().unwrap_or_default();

    assert!(
        risk.contains("verify") && risk.contains("defect"),
        "risk 어휘 파싱 실패: {risk:?}"
    );
    assert!(
        measure.contains("manual") && measure.contains("harness") && measure.contains("auto"),
        "measure 어휘 파싱 실패: {measure:?}"
    );
    assert!(
        status.contains("active") && status.contains("retired"),
        "status 어휘 파싱 실패: {status:?}"
    );
    // 실측 분포 절(`### 1.4`)이 어휘로 새어 들어오지 않아야 한다.
    assert!(
        !risk.iter().any(|v| v.contains(' ') || v.contains("분포")),
        "실측 분포 절이 어휘로 섞였다: {risk:?}"
    );
}
