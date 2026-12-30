//! 렉서 단위 테스트 — 토큰 표면 계약(라인 시작 게이트·색상 정규화·중첩 깊이) 고정.
//!
//! Why(분리 이유): 테스트는 프로덕션 코드의 영역 분할과 무관하게 "토큰 표면"만 검증한다.
//!      분할 후에도 같은 위치에서 같은 계약을 확인할 수 있도록 모듈 경계 밖에 둔다(Task 5-3).

use super::*;

#[test]
fn test_headers() {
    let mut lexer = Lexer::new("[H1] Header One\n[H2] Sub Header");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::HeaderOpen(1));
    assert!(tokens.contains(&Token::HeaderOpen(2)));
}

#[test]
fn test_horizontal_rules() {
    let mut lexer = Lexer::new("[HR]\n[hz]\nnot rule [HRZ]\n[hrz]");
    let tokens = lexer.tokenize();
    let hr_tokens: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::HorizontalRule))
        .collect();
    assert_eq!(hr_tokens.len(), 3);

    // "not rule [HRZ]" 부분에는 HorizontalRule이 없어야 함 (일반 텍스트로 처리됨)
    let has_not_rule = tokens.iter().any(|t| {
        if let Token::Text(text) = t {
            text.contains("not rule [HRZ]") || text.contains("not rule")
        } else {
            false
        }
    });
    assert!(has_not_rule);
}

#[test]
fn test_comment_only_at_line_start_and_url_preserved() {
    // Why: 문장 중간 `//`(예: URL)는 텍스트로 보존되고, 줄 시작(선행 공백 허용) `//`만 주석이어야 한다 (D3).
    let mut lexer =
        Lexer::new("visit https://example.org/a now\n// real comment\n   // indented comment");
    let tokens = lexer.tokenize();

    let joined_text: String = tokens
        .iter()
        .filter_map(|t| {
            if let Token::Text(s) = t {
                Some(s.as_str())
            } else {
                None
            }
        })
        .collect();
    assert!(
        joined_text.contains("https://example.org/a"),
        "URL must be preserved in text, got {:?}",
        joined_text
    );

    let comments: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::Comment(_)))
        .collect();
    assert_eq!(comments.len(), 2, "comments={:?}", comments);
}

#[test]
fn test_code_block_comment_not_stripped() {
    // 코드 블록 내부의 `//`는 리터럴로 유지되고 주석 토큰이 생기지 않는다.
    let mut lexer = Lexer::new("[CD rust]\n// not a comment\n[/CD]");
    let tokens = lexer.tokenize();
    assert!(tokens.iter().all(|t| !matches!(t, Token::Comment(_))));
    let joined: String = tokens
        .iter()
        .filter_map(|t| {
            if let Token::Text(s) = t {
                Some(s.as_str())
            } else {
                None
            }
        })
        .collect();
    assert!(joined.contains("// not a comment"), "joined={:?}", joined);
}

#[test]
fn test_lists_and_quotes() {
    let mut lexer = Lexer::new("> quote\n- list1\n* list2\n#. order1\n# order2");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::BlockQuote { indent: 0 });
    assert_eq!(tokens[1], Token::Text("quote".to_string()));
    assert_eq!(tokens[3], Token::UnorderedList { indent: 0 });
    assert_eq!(tokens[4], Token::Text("list1".to_string()));
    assert_eq!(tokens[6], Token::UnorderedList { indent: 0 });
    assert_eq!(tokens[7], Token::Text("list2".to_string()));
    assert_eq!(tokens[9], Token::OrderedList { indent: 0 });
    assert_eq!(tokens[10], Token::Text("order1".to_string()));
    assert_eq!(tokens[12], Token::OrderedList { indent: 0 });
    assert_eq!(tokens[13], Token::Text("order2".to_string()));
}

/// 표식 토큰의 indent 만 순서대로 추출한다 (Sprint 6 중첩 검증용).
fn marker_indents(tokens: &[Token<'_>]) -> Vec<u8> {
    tokens
        .iter()
        .filter_map(|t| match t {
            Token::UnorderedList { indent }
            | Token::OrderedList { indent }
            | Token::BlockQuote { indent } => Some(*indent),
            _ => None,
        })
        .collect()
}

#[test]
fn s6_indent_tab_is_level_and_four_spaces_is_level() {
    // 탭 1개 = 1단계 정본, 공백 4개 = 1단계 관용, 1~3 공백은 단계 미달(깊이 0).
    let mut lexer = Lexer::new("- a\n\t- b\n    - c\n  - d");
    let tokens = lexer.tokenize();
    assert_eq!(marker_indents(&tokens), vec![0, 1, 1, 0]);
}

#[test]
fn s6_mixed_indent_prefers_tabs() {
    // Why: §1.5.1 — 탭이 1개라도 있으면 탭 개수만 깊이로 쓰고 공백은 무시한다.
    let mut lexer = Lexer::new("\t\t  - x");
    assert_eq!(marker_indents(&lexer.tokenize()), vec![2]);
}

#[test]
fn s6_indent_is_clamped_to_max_depth() {
    // Why: §1.5.5 — 깊이 초과는 파싱 실패가 아니라 평탄화다.
    let line = format!("{}- deep", "\t".repeat(12));
    let mut lexer = Lexer::new(&line);
    assert_eq!(
        marker_indents(&lexer.tokenize()),
        vec![super::MAX_NEST_DEPTH]
    );
}

#[test]
fn s6_ordered_and_quote_markers_carry_indent() {
    let mut lexer = Lexer::new("#. a\n\t#. b\n> q\n\t> q2");
    assert_eq!(marker_indents(&lexer.tokenize()), vec![0, 1, 0, 1]);
}

#[test]
fn test_escape_character() {
    let mut lexer = Lexer::new("`[B] this is not bold");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::Escaped("[".to_string()));
    assert_eq!(tokens[1], Token::Text("B] this is not bold".to_string()));
}

#[test]
fn test_complex_spans() {
    let mut lexer = Lexer::new("[B, I, UL] text [/TC]");
    let tokens = lexer.tokenize();
    assert!(matches!(tokens[0], Token::SpanOpen(_)));
    if let Token::SpanOpen(attrs) = &tokens[0] {
        assert_eq!(attrs.len(), 3);
        assert_eq!(attrs[0], SpanAttr::Bold);
        assert_eq!(attrs[1], SpanAttr::Italic);
        assert_eq!(attrs[2], SpanAttr::Underline);
    }
    assert_eq!(*tokens.last().unwrap(), Token::SpanClose(None));
}

#[test]
fn test_colors() {
    let mut lexer = Lexer::new(
        "[C=red] [C(#FF0000)] [C(255,0,0)] [C(0,100,100,0)] [RGB(255 \t 120,0)] [HEX(AABBCC)] [c=128, 128 \t 128] [c=(128, 128, 128)]",
    );
    let tokens = lexer.tokenize();

    // Named — 내부 표현은 소문자로 정규화된다 (ADR-004 G8).
    if let Token::SpanOpen(attrs) = &tokens[0] {
        assert_eq!(
            attrs[0],
            SpanAttr::Color(ColorVal::Named("red".to_string()))
        );
    }
    // Hex
    if let Token::SpanOpen(attrs) = &tokens[2] {
        assert_eq!(
            attrs[0],
            SpanAttr::Color(ColorVal::Hex("#FF0000".to_string()))
        );
    }
    // RGB
    if let Token::SpanOpen(attrs) = &tokens[4] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(255, 0, 0)));
    }
    // CMYK
    if let Token::SpanOpen(attrs) = &tokens[6] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Cmyk(0, 100, 100, 0)));
    }
    // RGB New Format
    if let Token::SpanOpen(attrs) = &tokens[8] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(255, 120, 0)));
    }
    // HEX New Format
    if let Token::SpanOpen(attrs) = &tokens[10] {
        assert_eq!(
            attrs[0],
            SpanAttr::Color(ColorVal::Hex("#AABBCC".to_string()))
        );
    }
    // Equal Rgb 1
    if let Token::SpanOpen(attrs) = &tokens[12] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(128, 128, 128)));
    }
    // Equal Rgb 2
    if let Token::SpanOpen(attrs) = &tokens[14] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(128, 128, 128)));
    }
}

#[test]
fn test_underline_u() {
    let mut lexer = Lexer::new("[U] underlined text [/U]");
    let tokens = lexer.tokenize();
    assert!(matches!(tokens[0], Token::SpanOpen(_)));
    if let Token::SpanOpen(attrs) = &tokens[0] {
        assert_eq!(attrs[0], SpanAttr::Underline);
    }
    assert_eq!(tokens[2], Token::SpanClose(Some("UL".to_string())));
}

#[test]
fn test_code_block() {
    let mut lexer = Lexer::new("[CD rust]\nfn main() {\n    `[B] this is not bold\n}\n[/CD]");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::CodeBlockOpen(Some("rust".to_string())));
    assert_eq!(tokens[1], Token::Newline);
    assert_eq!(tokens[2], Token::Text("fn main() {".to_string()));
    assert_eq!(tokens[3], Token::Newline);
    assert_eq!(
        tokens[4],
        Token::Text("    `[B] this is not bold".to_string())
    );
    assert_eq!(tokens[5], Token::Newline);
    assert_eq!(tokens[6], Token::Text("}".to_string()));
    assert_eq!(tokens[7], Token::Newline);
    assert_eq!(tokens[8], Token::CodeBlockClose);
}

#[test]
fn test_table_open_tags() {
    // 각 태그는 라인 시작에서만 인식됨
    let mut lexer = Lexer::new("[TL]\n[TBL(이름)]\n[TB]");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::TableOpen(None));
    assert_eq!(tokens[2], Token::TableOpen(Some("이름".to_string())));
    assert_eq!(tokens[4], Token::TableOpen(None));

    // 각 닫는 태그도 라인 시작에서만 인식됨
    let mut lexer_close = Lexer::new("[/TL]\n[/TBL]\n[/TB]");
    let tokens_close = lexer_close.tokenize();
    assert_eq!(tokens_close[0], Token::TableClose);
    assert_eq!(tokens_close[2], Token::TableClose);
    assert_eq!(tokens_close[4], Token::TableClose);
}

#[test]
fn test_table_open_tags_with_colon_and_semicolon() {
    // 주 경로: [TL:이름], [TBL;제목] 형태도 표 열기 태그로 인식
    let mut lexer = Lexer::new("[TL:이름]\n[TBL;제목]\n[TB:Name]");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::TableOpen(Some("이름".to_string())));
    assert_eq!(tokens[2], Token::TableOpen(Some("제목".to_string())));
    assert_eq!(tokens[4], Token::TableOpen(Some("Name".to_string())));

    // resilient 경로: 닫는 대괄호 ']'가 유실된 편집 중 상태에서도 이름 추출
    let mut resilient = Lexer::new("[TL:이름\n[TBL;제목");
    let r_tokens = resilient.tokenize();
    assert_eq!(r_tokens[0], Token::TableOpen(Some("이름".to_string())));
    assert_eq!(r_tokens[1], Token::Newline);
    assert_eq!(r_tokens[2], Token::TableOpen(Some("제목".to_string())));
}

#[test]
fn test_table_open_tags_inline_not_recognized() {
    // 인라인 [TL]은 테이블 태그로 인식되지 않고 일반 SpanOpen으로 처리되어야 함
    let mut lexer = Lexer::new("text [TL] more");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::Text("text ".to_string()));
    // [TL]이 인라인이므로 SpanOpen (또는 Color(Named))으로 처리됨
    assert!(matches!(tokens[1], Token::SpanOpen(_)));

    // 라인 시작의 [TL]은 여전히 TableOpen으로 인식
    let mut lexer2 = Lexer::new("[TL]\ntext");
    let tokens2 = lexer2.tokenize();
    assert_eq!(tokens2[0], Token::TableOpen(None));
}

#[test]
fn test_empty_and_standalone_colors() {
    let mut lexer = Lexer::new("[C] [C=] [C()] [B C]");
    let tokens = lexer.tokenize();

    // Standalone [C]
    if let Token::SpanOpen(attrs) = &tokens[0] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("".to_string())));
    }
    // [C=]
    if let Token::SpanOpen(attrs) = &tokens[2] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("".to_string())));
    }
    // [C()]
    if let Token::SpanOpen(attrs) = &tokens[4] {
        assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("".to_string())));
    }
    // [B C] compound
    if let Token::SpanOpen(attrs) = &tokens[6] {
        assert_eq!(attrs[0], SpanAttr::Bold);
        assert_eq!(attrs[1], SpanAttr::Color(ColorVal::Named("".to_string())));
    }
}

#[test]
fn l2_1_code_block_backtick_is_literal() {
    // Why: §1.3 G9 / §2.8 — 코드 블록 내부는 리터럴이다. 백틱도 이스케이프로 소비되어서는 안 된다.
    //      종전에는 백틱 2개가 소거되어 저장 시 사용자 코드가 변형되었다.
    let mut lexer = Lexer::new("[CD]\nlet s = `[B]`;\n[/CD]");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[2], Token::Text("let s = `[B]`;".to_string()));
}

#[test]
fn l2_2_inline_code_block_tag_is_literal_text() {
    // Why: §1.3 G1 — [CD] 여는 태그는 라인 시작(선행 공백 허용)에서만 유효하다.
    //      종전에는 문장 중간 [CD] 도 코드 블록으로 열려 문서 전체가 UnclosedTag 로 실패했다.
    let mut lexer = Lexer::new("코드 시작 [CD] 는 리터럴");
    let tokens = lexer.tokenize();
    assert!(!tokens.iter().any(|t| matches!(t, Token::CodeBlockOpen(_))));
    assert!(tokens.iter().any(|t| *t == Token::Text("[CD]".to_string())));

    // 선행 공백이 있는 라인 시작 [CD] 는 여전히 코드 블록으로 인식돼야 한다 (회귀 방지).
    let mut indented = Lexer::new("   [CD]\ncode\n[/CD]");
    assert_eq!(indented.tokenize()[0], Token::CodeBlockOpen(None));
}

#[test]
fn l2_3_inline_header_tag_is_literal_text() {
    // Why: §1.1 G1 — 헤더 태그는 라인 시작(선행 공백 허용)에서만 유효하다.
    //      종전에는 문장 중간 [H2] 가 헤더 블록으로 승격되어 한 줄이 두 블록으로 쪼개졌다.
    let mut lexer = Lexer::new("문장 중간 [H2] 는 리터럴");
    let tokens = lexer.tokenize();
    assert!(!tokens.iter().any(|t| matches!(t, Token::HeaderOpen(_))));
    assert!(tokens.iter().any(|t| *t == Token::Text("[H2]".to_string())));

    // 선행 공백 라인 시작 헤더는 여전히 유효해야 한다 (회귀 방지).
    let mut indented = Lexer::new("   [H3] 들여쓴 헤더");
    assert_eq!(indented.tokenize()[0], Token::HeaderOpen(3));
}

#[test]
fn l2_4_color_name_is_lowercased() {
    // Why: §2.6 G8 — 색상명은 대소문자를 구분하지 않으며 내부 표현은 소문자로 정규화한다.
    //      종전에는 [C=Red] 가 Named("RED") 로 남고, 렉서 테스트가 그 위반을 고정하고 있었다.
    let mut lexer = Lexer::new("[C=Red]텍스트[/TC]");
    let tokens = lexer.tokenize();
    if let Token::SpanOpen(attrs) = &tokens[0] {
        assert_eq!(
            attrs[0],
            SpanAttr::Color(ColorVal::Named("red".to_string()))
        );
    } else {
        panic!("첫 토큰은 SpanOpen 이어야 한다");
    }

    // 사용자 정의 색상명도 동일 규칙으로 소문자 정규화된다.
    let mut custom = Lexer::new("[MyColor]텍스트[/TC]");
    let custom_tokens = custom.tokenize();
    if let Token::SpanOpen(attrs) = &custom_tokens[0] {
        assert_eq!(
            attrs[0],
            SpanAttr::Color(ColorVal::Named("mycolor".to_string()))
        );
    } else {
        panic!("첫 토큰은 SpanOpen 이어야 한다");
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// A4 — 모듈 분할 후 계약 고정.
// Why: 표 태그 판정이 `table.rs` 로, 헤더/각주 토큰이 `mod.rs` 로, 색상이 `inline.rs` 로
//      흩어졌다. 분할 전후 동작이 같다는 사실을 **표면 계약 테스트**로 못박는다.
// ─────────────────────────────────────────────────────────────────────────────

/// `TBL` 은 `TB` 접두사와 겹친다 — 접두 판정이 긴 이름을 먼저 처리하는지 고정한다.
#[test]
fn table_tag_prefix_boundary_is_fixed() {
    // 1) 세 별칭 모두 표 열기로 인식되고, 이름은 구분자 뒤에서만 추출된다.
    let mut lexer = Lexer::new("[TBL]\n[TBL(이름)]\n[TB]");
    let tokens = lexer.tokenize();
    assert_eq!(
        tokens[0],
        Token::TableOpen(None),
        "TBL 은 이름 없는 표여야 한다: {tokens:?}"
    );
    assert_eq!(
        tokens[2],
        Token::TableOpen(Some("이름".to_string())),
        "{tokens:?}"
    );
    assert_eq!(tokens[4], Token::TableOpen(None), "{tokens:?}");

    // 2) 접두를 넘는 이름은 표가 아니다 (`TBLX` ≠ `TBL`).
    //    Why: 접두 매칭만 하면 `[TBLX]` 가 표로 승격되어 문단이 표로 변질된다.
    let mut not_table = Lexer::new("[TBLX]\n");
    let t = not_table.tokenize();
    assert!(
        !t.iter().any(|tok| matches!(tok, Token::TableOpen(_))),
        "접두 경계 위반: {t:?}"
    );
}

/// WYSIWYG 편집 중 대괄호가 유실된 표 태그도 표로 복원되어야 한다(표 소실 방지).
#[test]
fn broken_table_tag_is_recovered_from_whole_line() {
    // 여는 태그: `]` 유실 / `[` 유실 / 양쪽 유실
    let cases: [(&str, Option<String>); 3] = [
        ("[TL:이름", Some("이름".to_string())),
        ("TB]", None),
        ("TBL", None),
    ];
    for (line, expected) in cases {
        let mut lexer = Lexer::new(line);
        let tokens = lexer.tokenize();
        assert_eq!(
            tokens[0],
            Token::TableOpen(expected),
            "line={line:?} tokens={tokens:?}"
        );
    }

    // 닫는 태그: `[` 유실
    let mut closer = Lexer::new("/TL]\n");
    assert_eq!(closer.tokenize()[0], Token::TableClose);
}

/// 복원 경로는 **라인 시작에서만** 동작한다 — 문장 중간의 깨진 태그는 리터럴 텍스트다.
#[test]
fn broken_table_tag_is_not_recovered_mid_line() {
    let mut lexer = Lexer::new("앞 문장 TL] 뒤 문장");
    let tokens = lexer.tokenize();
    assert!(
        !tokens
            .iter()
            .any(|t| matches!(t, Token::TableOpen(_) | Token::TableClose)),
        "문장 중간 복원 금지: {tokens:?}"
    );
    let joined: String = tokens
        .iter()
        .filter_map(|t| {
            if let Token::Text(s) = t {
                Some(s.as_str())
            } else {
                None
            }
        })
        .collect();
    assert!(
        joined.contains("TL]"),
        "깨진 태그는 텍스트로 보존되어야 한다: {joined:?}"
    );
}

/// 각주 태그 표면 고정 — `[FN]` / `[FN 라벨]` / `[/FN]`.
#[test]
fn footnote_tags_are_tokenized() {
    let mut lexer = Lexer::new("[FN]\n본문\n[/FN]\n[FN 각주 라벨]");
    let tokens = lexer.tokenize();
    assert!(tokens.contains(&Token::FootnoteOpen(None)), "{tokens:?}");
    assert!(tokens.contains(&Token::FootnoteClose), "{tokens:?}");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::FootnoteOpen(Some("각주 라벨")))),
        "라벨은 trim 되어야 한다: {tokens:?}"
    );
}

/// 헤더 레벨 위반은 렉서 단계에서 오류 토큰으로 승격된다 (Sprint 2 유령 승격 회귀 방지).
#[test]
fn invalid_header_level_is_lexer_error() {
    for (src, level) in [("[H7] 위반", 7u8), ("[H0] 위반", 0u8)] {
        let mut lexer = Lexer::new(src);
        let tokens = lexer.tokenize();
        match tokens.first() {
            Some(Token::Error(crate::error::ParseError::InvalidHeaderLevel {
                level: got,
                line,
            })) => {
                assert_eq!(*got, level, "{src:?}");
                assert_eq!(*line, 1, "{src:?}");
            }
            other => panic!("{src:?} → InvalidHeaderLevel 이어야 한다: {other:?}"),
        }
    }

    // 문장 중간의 헤더 태그는 레벨과 무관하게 리터럴 텍스트다 (L2-3).
    let mut inline = Lexer::new("문장 [H7] 리터럴");
    let tokens = inline.tokenize();
    assert!(
        tokens.iter().any(|t| *t == Token::Text("[H7]".to_string())),
        "{tokens:?}"
    );
    assert!(
        !tokens.iter().any(|t| matches!(t, Token::Error(_))),
        "{tokens:?}"
    );
}

/// 구조적 색상 명세의 값 위반은 렉서 단계에서 오류 토큰이 된다 (Sprint 2).
#[test]
fn invalid_color_value_is_lexer_error() {
    // Why: `inline.rs` 로 이동한 색상 파서가 오류 채널을 잃지 않았는지 고정한다.
    let mut lexer = Lexer::new("[C=#GGG]텍스트[/TC]");
    let tokens = lexer.tokenize();
    assert!(
        matches!(
            tokens.first(),
            Some(Token::Error(
                crate::error::ParseError::InvalidColorValue { .. }
            ))
        ),
        "{tokens:?}"
    );
}
