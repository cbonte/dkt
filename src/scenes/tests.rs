use serde_json::json;

use super::*;

fn scene(body: &str) -> String {
    format!("scene a\n{body}\nend\n")
}

/// The statements of the scene `a`.
fn body(src: &str) -> Vec<Stmt> {
    let program = parse(&scene(src)).expect("the file reads");
    program.scenes.into_iter().next().expect("one scene").body
}

/// The only statement of the scene `a`.
fn one(src: &str) -> Stmt {
    let mut stmts = body(src);
    assert_eq!(stmts.len(), 1, "one statement in {src:?}");
    stmts.remove(0)
}

/// The expression of `let x = ...`.
fn expr(src: &str) -> Expr {
    match one(&format!("let x = {src}")) {
        Stmt::Let { e, .. } => e,
        other => panic!("not a let: {other:?}"),
    }
}

/// The message of the mistake in a whole file.
fn message(src: &str) -> String {
    parse(src).expect_err("the file is wrong").to_string()
}

fn num(n: f64) -> Expr {
    Expr::Lit {
        v: Value::Number(n),
    }
}

fn text(s: &str) -> Expr {
    Expr::Lit {
        v: Value::Text(s.to_string()),
    }
}

fn name(s: &str, line: u32) -> Expr {
    Expr::Name {
        name: s.to_string(),
        line,
    }
}

/// The arguments of the call that a statement is.
fn args(stmt: &Stmt) -> (&str, &[Expr]) {
    let Stmt::Call(call) = stmt else {
        panic!("not a call: {stmt:?}")
    };
    let Expr::Name { name, .. } = &*call.f else {
        panic!("not a verb: {call:?}")
    };
    (name, &call.list)
}

// ---- Words ----------------------------------------------------------------------------------

#[test]
fn a_duration_is_in_milliseconds() {
    let stmts = body("wait 1.3s\nwait 400ms\nwait 700\nwait 0.5");
    let waits: Vec<&Expr> = stmts.iter().map(|s| &args(s).1[0]).collect();
    assert_eq!(waits, [&num(1300.0), &num(400.0), &num(700.0), &num(0.5)]);
}

#[test]
fn a_dot_after_a_value_is_not_the_start_of_a_number() {
    assert_eq!(message(&scene("wait .5")), "line 2: unexpected .");
    assert_eq!(expr("(.5)"), num(0.5));
    assert_eq!(
        expr("-.5"),
        Expr::Neg {
            a: Box::new(num(0.5)),
            line: 2
        }
    );
}

#[test]
fn a_text_takes_escapes() {
    assert_eq!(expr(r#""a\nb""#), text("a\nb"));
    assert_eq!(expr(r#""say \"hi\" \\ ""#), text("say \"hi\" \\ "));
}

#[test]
fn a_comment_and_blank_lines_are_free() {
    let src = "# a file\n\nscene a # the scene\n  # a note\n  wait 1 # a pause\n\nend\n";
    assert_eq!(parse(src).expect("reads").scenes[0].body.len(), 1);
}

#[test]
fn a_line_break_inside_a_bracket_does_not_end_the_statement() {
    let src = scene("let x = [\n  1,\n  2,\n]\nlet y = f(\n  1,\n  k=2\n)");
    assert_eq!(parse(&src).expect("reads").scenes[0].body.len(), 2);
}

#[test]
fn only_ascii_letters_make_a_name() {
    assert_eq!(
        message(&scene("let caf\u{e9} = 1")),
        "line 2: unexpected character \u{e9}"
    );
}

// ---- Expressions ----------------------------------------------------------------------------

#[test]
fn a_product_binds_tighter_than_a_sum() {
    let Expr::Bin { op, a, b, .. } = expr("1 + 2 * 3") else {
        panic!("not a sum")
    };
    assert_eq!((op.as_str(), *a), ("+", num(1.0)));
    assert!(matches!(*b, Expr::Bin { ref op, .. } if op == "*"));
}

#[test]
fn a_conditional_nests_to_the_right() {
    let Expr::Cond { b, .. } = expr("1 if p else 2 if q else 3") else {
        panic!("not a conditional")
    };
    assert!(matches!(*b, Expr::Cond { .. }));
}

#[test]
fn one_comparison_is_binary_and_several_are_a_chain() {
    assert!(matches!(expr("a < b"), Expr::Bin { .. }));
    let Expr::Chain { rest, .. } = expr("a < b <= c") else {
        panic!("not a chain")
    };
    let ops: Vec<&str> = rest.iter().map(|(op, _)| op.as_str()).collect();
    assert_eq!(ops, ["<", "<="]);
}

#[test]
fn parentheses_group_and_a_comma_makes_a_point() {
    assert_eq!(expr("(7)"), num(7.0));
    assert_eq!(
        expr("(1, 2)"),
        Expr::List {
            items: vec![num(1.0), num(2.0)],
            line: 2
        }
    );
}

#[test]
fn a_list_takes_a_trailing_comma_and_may_be_empty() {
    assert_eq!(
        expr("[]"),
        Expr::List {
            items: vec![],
            line: 2
        }
    );
    assert!(matches!(expr("[1, 2,]"), Expr::List { items, .. } if items.len() == 2));
}

#[test]
fn a_list_made_by_a_rule_keeps_its_source_and_condition() {
    let Expr::Comp {
        names, cond, src, ..
    } = expr("[v for [i, v] in items if v > 1]")
    else {
        panic!("not a rule")
    };
    assert_eq!(names, ["i", "v"]);
    assert_eq!(*src, name("items", 2));
    assert!(cond.is_some());
}

#[test]
fn an_object_key_is_a_name_a_text_or_a_number() {
    let Expr::Obj { pairs, .. } = expr(r#"{class: 1, "x y": 2, 3: 4, end: 5,}"#) else {
        panic!("not an object")
    };
    let keys: Vec<&str> = pairs.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["class", "x y", "3", "end"]);
}

#[test]
fn a_call_takes_positional_and_named_arguments() {
    let Expr::Call(call) = expr("f(1, k=2, 3)") else {
        panic!("not a call")
    };
    assert_eq!(call.list, [num(1.0), num(3.0)]);
    assert_eq!(call.named, [("k".to_string(), num(2.0))]);
    assert!(!call.stmt);
}

#[test]
fn a_property_may_be_a_word_of_the_language() {
    assert!(matches!(expr("x.end"), Expr::Prop { name, .. } if name == "end"));
}

#[test]
fn an_item_and_a_slice_have_their_own_nodes() {
    assert!(matches!(expr("a[1]"), Expr::Index { .. }));
    assert!(matches!(
        expr("a[1:]"),
        Expr::Slice {
            lo: Some(_),
            hi: None,
            ..
        }
    ));
    assert!(matches!(
        expr("a[:2]"),
        Expr::Slice {
            lo: None,
            hi: Some(_),
            ..
        }
    ));
}

// ---- Statements -----------------------------------------------------------------------------

#[test]
fn a_change_may_target_a_name_a_property_or_an_item() {
    assert!(matches!(one("x += 1"), Stmt::Set { op, .. } if op == "+="));
    assert!(matches!(one("o.k = 2"), Stmt::Set { .. }));
    assert!(matches!(one("l[0] = 3"), Stmt::Set { .. }));
}

#[test]
fn then_after_a_condition_is_optional() {
    let with = one("if p then\n wait 1\nend");
    let without = one("if p\n wait 1\nend");
    let (Stmt::If { arms: a, .. }, Stmt::If { arms: b, .. }) = (with, without) else {
        panic!("not a choice")
    };
    assert_eq!(a[0].1.len(), b[0].1.len());
}

#[test]
fn a_choice_has_arms_and_an_other() {
    let Stmt::If { arms, other, .. } = one("if a\n wait 1\nelse if b\n wait 2\nelse\n wait 3\nend")
    else {
        panic!("not a choice")
    };
    assert_eq!(arms.len(), 2);
    assert_eq!(other.map(|o| o.len()), Some(1));
}

#[test]
fn the_forms_that_run_in_parallel_in_the_background_or_after() {
    assert!(matches!(
        one("parallel\n wait 1\nand\n wait 2\nend"),
        Stmt::Parallel { branches, .. } if branches.len() == 2
    ));
    assert!(matches!(
        one("parallel for x in l\n wait 1\nend"),
        Stmt::ParallelFor { .. }
    ));
    assert!(matches!(one("async b\n wait 1\nend"), Stmt::Async { name, .. } if name == "b"));
    assert!(matches!(one("await b"), Stmt::Await { name, .. } if name == "b"));
    assert!(matches!(
        one("after 400ms\n wait 1\nend"),
        Stmt::After { .. }
    ));
}

#[test]
fn a_function_may_be_shared_and_a_scene_may_precede_it() {
    let src = "scene a\n f()\nend\nfunction f()\n return 1\nend\n";
    let program = parse(src).expect("reads");
    assert_eq!(program.shared.len(), 1);
    assert_eq!(program.scenes.len(), 1);
}

// ---- Commands -------------------------------------------------------------------------------

#[test]
fn step_and_wait_call_their_verb() {
    let stmts = body("step 2\nwait 1s");
    assert_eq!(args(&stmts[0]), ("step", &[num(2.0)][..]));
    assert_eq!(args(&stmts[1]), ("wait", &[num(1000.0)][..]));
}

#[test]
fn say_tells_whether_it_is_busy() {
    let stmts = body("say \"a\"\nsay \"b\" busy");
    let flag = |s: &Stmt| args(s).1[1].clone();
    assert_eq!(
        flag(&stmts[0]),
        Expr::Lit {
            v: Value::Bool(false)
        }
    );
    assert_eq!(
        flag(&stmts[1]),
        Expr::Lit {
            v: Value::Bool(true)
        }
    );
}

#[test]
fn move_to_gathers_its_moves_into_pairs() {
    let stmt = one("move p to (1, 2), q to r in 500 each f");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "move");
    assert!(matches!(&list[0], Expr::List { items, .. } if items.len() == 2));
    assert_eq!(list[1], num(500.0));
    assert!(matches!(&list[2], Expr::Name { name, .. } if name == "f"));
}

#[test]
fn move_calls_travel() {
    let stmt = one("move p via (1, 2), (3, 4) speed 300 tracked");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "travel");
    assert_eq!(list.len(), 5);
    assert_eq!(list[4], Expr::Lit { v: Value::None });
    assert_eq!(
        list[3],
        Expr::Lit {
            v: Value::Bool(true)
        }
    );
}

#[test]
fn move_along_a_path_calls_travel_path() {
    let stmt = one("move p along PATHS.loop speed 240 tracked");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "travelPath");
    assert_eq!(list.len(), 6);
    assert!(matches!(&list[1], Expr::Prop { name, .. } if name == "loop"));
    assert_eq!(list[2], num(240.0));
    assert_eq!(
        list[3],
        Expr::Lit {
            v: Value::Bool(true)
        }
    );
    let plain = one("move p along \"M0,0 L10,10\" speed 100");
    assert_eq!(
        args(&plain).1[3],
        Expr::Lit {
            v: Value::Bool(false)
        }
    );
}

#[test]
fn move_needs_to_via_or_along_and_a_speed() {
    assert_eq!(
        message(&scene("move p speed 1")),
        "line 2: expected to, via or along"
    );
    assert_eq!(
        message(&scene("move p to q speed 1")),
        "line 2: expected in"
    );
    assert_eq!(message(&scene("move p along d")), "line 2: expected speed");
}

#[test]
fn along_is_a_word_of_the_language() {
    assert_eq!(
        message(&scene("let along = 1")),
        "line 2: expected a name, found along"
    );
}

#[test]
fn add_class_and_remove_class_call_the_class_verbs() {
    let stmt = one("addClass a, b \"hot\"");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "addClass");
    assert_eq!(list[0], text("hot"));
    assert!(matches!(&list[1], Expr::List { items, .. } if items.len() == 2));
    assert_eq!(args(&one("removeClass a \"hot\"")).0, "removeClass");
}

#[test]
fn light_reads_its_optional_words() {
    let stmt = one("light \"part\" \"name\" off in \".t\"");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "light");
    assert_eq!(
        list[2],
        Expr::Lit {
            v: Value::Bool(false)
        }
    );
    assert_eq!(list[3], text(".t"));
    let bare = one("light \"part\" \"name\"");
    assert_eq!(args(&bare).1[2], Expr::Lit { v: Value::None });
}

#[test]
fn the_other_commands_read() {
    for src in [
        "compute p, q for 700ms say \"x\"",
        "wave l 30ms",
        "grow p, q on",
        "grow p off",
        "delete p, q",
        "flash \"t\" at (1, 2)",
        "row 0 \"t\"",
    ] {
        assert!(matches!(one(src), Stmt::Call(_)), "{src}");
    }
}

// ---- Words of the language ------------------------------------------------------------------

#[test]
fn a_word_of_a_command_names_nothing() {
    assert_eq!(
        message(&scene("let step = 1")),
        "line 2: expected a name, found step"
    );
    assert_eq!(
        message(&scene("let x = row")),
        "line 2: `row` is a word of the language"
    );
    assert_eq!(
        message(&scene("function light(a)\nend")),
        "line 2: expected a name, found light"
    );
}

// ---- Functions and scenes -------------------------------------------------------------------

#[test]
fn return_is_for_a_function() {
    assert_eq!(
        message(&scene("return 1")),
        "line 2: `return` outside a function"
    );
    assert!(parse("function f()\n if true\n  return 1\n end\nend\n").is_ok());
    assert!(parse("function f()\n return\nend\n").is_ok());
}

#[test]
fn a_scene_key_is_used_once() {
    assert_eq!(
        message("scene a\nend\nscene b\nend\nscene a\nend\n"),
        "line 5: scene a is already defined at line 1"
    );
}

// ---- Mistakes -------------------------------------------------------------------------------

#[test]
fn the_mistakes_say_what_and_where() {
    let cases = [
        ("let x = \"abc", "line 2: a text is not closed"),
        ("let x = 1 & 2", "line 2: unexpected character &"),
        ("let x = 1 if true", "line 2: a choice needs `else`"),
        ("let end = 1", "line 2: expected a name, found end"),
        ("let x = end", "line 2: `end` is a word of the language"),
        ("f() = 1", "line 2: this cannot be changed"),
        ("x", "line 2: a line must do something"),
        ("1 + 2", "line 2: unexpected +"),
        ("let x = a[]", "line 2: unexpected ]"),
        ("grow p", "line 2: expected on"),
        ("let x = (1", "line 3: expected )"),
        ("let x = 1 2", "line 2: unexpected 2"),
    ];
    for (body, want) in cases {
        assert_eq!(message(&scene(body)), want, "{body}");
    }
}

#[test]
fn a_missing_end_is_found_at_the_end_of_the_file() {
    assert_eq!(message("scene a\n let x = 1\n"), "line 3: expected end");
    assert_eq!(
        message("scene a\n parallel\n wait 1\n"),
        "line 4: expected and or end"
    );
}

#[test]
fn a_mistake_names_the_line_it_is_on() {
    let err = parse("scene a\n wait 1\n wait 2\n let = 3\nend\n").expect_err("wrong");
    assert_eq!(err.line, 4);
}

// ---- The tree -------------------------------------------------------------------------------

#[test]
fn the_tree_serialises_with_a_kind_and_a_line() {
    let program = parse("scene a\n let x = f(1, k=2)\n wait 1s\nend\n").expect("reads");
    let tree = program.to_json();
    assert_eq!(tree["shared"], json!([]));
    assert_eq!(
        tree["scenes"]["a"][0],
        json!({
            "k": "let", "name": "x", "line": 2,
            "e": {
                "k": "call", "line": 2,
                "f": {"k": "name", "name": "f", "line": 2},
                "list": [{"k": "lit", "v": 1.0}],
                "named": [["k", {"k": "lit", "v": 2.0}]],
            }
        })
    );
    assert_eq!(
        tree["scenes"]["a"][1],
        json!({
            "k": "call", "line": 3, "stmt": true,
            "f": {"k": "name", "name": "wait", "line": 3},
            "list": [{"k": "lit", "v": 1000.0}],
            "named": [],
        })
    );
}

#[test]
fn a_whole_scene_reads() {
    let src = r#"
# The scene of the oven.

function target(i, j)
  return 0.25 + 0.75 * max(0, 1 - hypot(i - 1.2, j - 1.5) / 2.6)
end

scene image
  let trays = sortBy([centre(e) for e in query("[data-group=\"trays\"] .t")], 0)
  let door = trays[0]
  let cells = []
  for j in range(4)
    for i in range(4)
      cells += [(i, j)]
    end
  end
  step 0
  let p = dotAt(door)
  wait 700
  step 1
  light "oven" "lamp" on
  compute p for 800 say "Baking the bread"
end
"#;
    let program = parse(src).expect("reads");
    assert_eq!(program.shared.len(), 1);
    assert_eq!(program.scenes[0].key, "image");
    assert_eq!(program.scenes[0].body.len(), 10);
}

#[test]
fn tracked_move_names_the_function_it_reports_to() {
    let stmt = one("move p along PATHS.loop speed 240 tracked by report");
    let (_, list) = args(&stmt);
    assert_eq!(
        list[3],
        Expr::Lit {
            v: Value::Bool(true)
        }
    );
    assert_eq!(
        list[4],
        Expr::Lit {
            v: Value::Text("report".to_string())
        }
    );
    assert_eq!(
        message(&scene("move p along x speed 1 by report")),
        "line 2: unexpected by"
    );
}

fn unknown_names(src: &str) -> Vec<String> {
    let program = parse(src).expect("the file reads");
    super::names::unknown(&program)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_name_that_nothing_defines_is_found() {
    assert_eq!(
        unknown_names(&scene("show(nope)\nshow(nope)")),
        ["line 2: unknown name show", "line 2: unknown name nope"]
    );
}

#[test]
fn log_is_a_built_in_function() {
    let stmt = one("log(\"x =\", x, [1, 2], {a: (3, 4)})");
    let (verb, list) = args(&stmt);
    assert_eq!((verb, list.len()), ("log", 4));
    assert!(unknown_names(&scene("let x = 4\nlog(\"x =\", x)")).is_empty());
}

#[test]
fn lets_loops_functions_parameters_and_the_figure_define_names() {
    let src = "function f(p)\n  return p\nend\nscene a\n  let y = 1\n  for z in [y]\n    wait f(z)\n  end\n  let l = [q for q in range(3)]\nend\n";
    assert!(unknown_names(src).is_empty());
}

#[test]
fn a_move_along_a_route_may_turn_several_laps() {
    let stmt = one("move p along named(\"orbit\") speed 100 laps 4.15 tracked by report");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "travelPath");
    assert_eq!(list.len(), 6);
    assert_eq!(list[5], num(4.15));
    assert_eq!(
        list[3],
        Expr::Lit {
            v: Value::Bool(true)
        }
    );
    let plain = one("move p along named(\"orbit\") speed 100");
    let (_, list) = args(&plain);
    assert_eq!(list[5], Expr::Lit { v: Value::None });
    assert_eq!(
        message(&scene("move p via (1, 2) speed 100 laps 2")),
        "line 2: unexpected laps"
    );
}

// ---- The camera -----------------------------------------------------------------------------

#[test]
fn camera_frames_its_targets_in_a_time() {
    let stmt = one("camera \"gate\", (10, 20, 300, 200) in 600ms");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "camera");
    assert_eq!(list.len(), 2);
    let Expr::List { items, .. } = &list[0] else {
        panic!("not a list of targets: {:?}", list[0])
    };
    assert_eq!(items.len(), 2);
    assert_eq!(items[0], text("gate"));
    assert!(matches!(&items[1], Expr::List { items, .. } if items.len() == 4));
    assert_eq!(list[1], num(600.0));
    let bare = one("camera named(\"card\")");
    assert_eq!(args(&bare).1[1], Expr::Lit { v: Value::None });
}

#[test]
fn camera_all_is_the_whole_figure() {
    let stmt = one("camera all in 1s");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "camera");
    assert_eq!(list[0], Expr::Lit { v: Value::None });
    assert_eq!(list[1], num(1000.0));
    assert_eq!(args(&one("camera all")).1[1], Expr::Lit { v: Value::None });
    assert_eq!(message(&scene("camera all, \"x\"")), "line 2: unexpected ,");
}

#[test]
fn a_frame_needs_a_width_and_a_height_above_0() {
    for src in [
        "camera (0, 0, 0, 10)",
        "camera (0, 0, 10, -5)",
        "camera \"a\", [1, 2, 3, 0] in 1s",
    ] {
        assert_eq!(
            message(&scene(src)),
            "line 2: a frame needs a width and a height above 0",
            "{src}"
        );
    }
    // A width computed when the story runs is checked by the page.
    assert!(matches!(one("camera (0, 0, w, 10)"), Stmt::Call(_)));
    assert_eq!(message(&scene("camera")), "line 2: unexpected nl");
}

#[test]
fn camera_and_all_are_words_of_the_language() {
    assert_eq!(
        message(&scene("let camera = 1")),
        "line 2: expected a name, found camera"
    );
    assert_eq!(
        message(&scene("let all = 1")),
        "line 2: expected a name, found all"
    );
    assert_eq!(
        message(&scene("let x = all")),
        "line 2: `all` is a word of the language"
    );
    // A key and a property may still be `all`, as stories already write them.
    let Expr::Prop { name, .. } = expr("{all: 1}.all") else {
        panic!("not a property")
    };
    assert_eq!(name, "all");
    assert!(unknown_names(&scene("camera all\ncamera \"a\" in 1s")).is_empty());
}

// ---- The old words --------------------------------------------------------------------------

/// The message for an old word, which names the word that replaced it.
fn retired(old: &str, new: &str) -> String {
    format!("line 2: `{old}` is no longer a word of the language: write `{new}`")
}

#[test]
fn function_replaces_to() {
    assert_eq!(
        message(&scene("to f(a)\n return a\nend")),
        "line 2: `to` no longer begins a function: write `function`"
    );
    assert!(matches!(
        one("function f(a)\n return a\nend"),
        Stmt::Function { name, params, .. } if name == "f" && params == ["a"]
    ));
}

#[test]
fn else_if_replaces_elif() {
    // The old arm reads as a statement of the first one.
    assert_eq!(
        message("scene a\n if p\n  wait 1\n elif q\n  wait 2\n end\nend\n"),
        "line 4: `elif` is no longer a word of the language: write `else if`"
    );
    let Stmt::If { arms, other, .. } = one("if p\n wait 1\nelse if q then\n wait 2\nend") else {
        panic!("not a choice")
    };
    assert_eq!((arms.len(), other), (2, None));
    // `else` with `if` on the next line opens a choice of its own, which needs its own `end`.
    let Stmt::If { arms, other, .. } = one("if p\n wait 1\nelse\n if q\n  wait 2\n end\nend")
    else {
        panic!("not a choice")
    };
    assert_eq!(arms.len(), 1);
    assert!(matches!(other.as_deref(), Some([Stmt::If { .. }])));
}

#[test]
fn parallel_and_and_replace_together_and_also() {
    assert_eq!(
        message(&scene("together\n wait 1\nend")),
        retired("together", "parallel")
    );
    assert_eq!(
        message("scene a\n parallel\n  wait 1\n also\n  wait 2\n end\nend\n"),
        "line 4: `also` is no longer a word of the language: write `and`"
    );
    assert!(matches!(
        one("parallel\n wait 1\nand\n wait 2\nand\n wait 3\nend"),
        Stmt::Parallel { branches, .. } if branches.len() == 3
    ));
    assert!(matches!(
        one("parallel for x in l\n wait x\nend"),
        Stmt::ParallelFor { .. }
    ));
    // `and` stands alone between 2 branches, and stays the operator in an expression.
    assert_eq!(
        message(&scene("parallel\n wait 1\nand wait 2\nend")),
        "line 4: unexpected wait"
    );
    assert!(matches!(
        one("parallel\n let x = p and q\nend"),
        Stmt::Parallel { branches, .. } if branches.len() == 1
    ));
}

#[test]
fn async_and_await_replace_start_and_finish() {
    assert_eq!(
        message(&scene("start b\n wait 1\nend")),
        retired("start", "async")
    );
    assert_eq!(message(&scene("finish b")), retired("finish", "await"));
    let stmts = body("async b\n wait 1\nend\nawait b");
    assert!(matches!(&stmts[0], Stmt::Async { name, .. } if name == "b"));
    assert!(matches!(&stmts[1], Stmt::Await { name, .. } if name == "b"));
    // The old words are free names now.
    assert!(matches!(one("let start = 1"), Stmt::Let { .. }));
    assert!(matches!(one("let from = 1"), Stmt::Let { .. }));
}

#[test]
fn after_replaces_later() {
    assert_eq!(
        message(&scene("later 400ms\n wait 1\nend")),
        retired("later", "after")
    );
    assert!(matches!(
        one("after 400ms\n wait 1\nend"),
        Stmt::After { ms, .. } if ms == num(400.0)
    ));
}

#[test]
fn move_to_in_replaces_glide_over() {
    assert_eq!(
        message(&scene("glide p to (1, 2) over 500")),
        retired("glide", "move")
    );
    assert_eq!(
        message(&scene("move p to (1, 2) over 500")),
        retired("over", "in")
    );
    let stmt = one("move p to (1, 2), q to (3, 4) in 500ms each f");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "move");
    assert!(matches!(&list[0], Expr::List { items, .. } if items.len() == 2));
    assert_eq!(list[1], num(500.0));
    assert_eq!(
        unknown_names(&scene("move p to (1, 2) in 1s")),
        ["line 2: unknown name p"]
    );
    // A story calls the verb only through the statement.
    assert_eq!(
        unknown_names(&scene("glide([], 1)")),
        ["line 2: unknown name glide"]
    );
}

#[test]
fn add_class_and_remove_class_replace_add_and_drop() {
    assert_eq!(
        message(&scene("add \"hot\" to a, b")),
        retired("add", "addClass")
    );
    assert_eq!(
        message(&scene("drop \"hot\" from a")),
        retired("drop", "removeClass")
    );
    let stmt = one("removeClass a, b \"hot\"");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "removeClass");
    assert_eq!(list[0], text("hot"));
    // The statements are the only way to the class verbs.
    assert_eq!(
        message(&scene("addClass(\"hot\", a)")),
        "line 2: unexpected nl"
    );
    assert_eq!(
        unknown_names(&scene("dropClass(\"hot\", [])")),
        ["line 2: unknown name dropClass"]
    );
}

#[test]
fn delete_replaces_remove() {
    assert_eq!(message(&scene("remove p, q")), retired("remove", "delete"));
    let stmt = one("delete p, q");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "delete");
    assert!(matches!(&list[0], Expr::List { items, .. } if items.len() == 2));
}

#[test]
fn flash_replaces_emit() {
    assert_eq!(
        message(&scene("emit at (1, 2) \"t\"")),
        retired("emit", "flash")
    );
    let stmt = one("flash \"t\" at (1, 2)");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "flash");
    assert!(matches!(&list[0], Expr::List { items, .. } if items.len() == 2));
    assert_eq!(list[1], text("t"));
    assert_eq!(message(&scene("flash \"t\"")), "line 2: expected at");
}

#[test]
fn grow_replaces_swell() {
    assert_eq!(message(&scene("swell p on")), retired("swell", "grow"));
    let stmt = one("grow p, q off");
    let (verb, list) = args(&stmt);
    assert_eq!(verb, "grow");
    assert_eq!(
        list[1],
        Expr::Lit {
            v: Value::Bool(false)
        }
    );
}

#[test]
fn camera_in_replaces_view_over() {
    assert_eq!(
        message(&scene("view \"gate\" over 600ms")),
        retired("view", "camera")
    );
    assert_eq!(
        message(&scene("camera \"gate\" over 600ms")),
        retired("over", "in")
    );
    let stmt = one("camera \"gate\" in 600ms");
    let (verb, list) = args(&stmt);
    assert_eq!((verb, &list[1]), ("camera", &num(600.0)));
}
