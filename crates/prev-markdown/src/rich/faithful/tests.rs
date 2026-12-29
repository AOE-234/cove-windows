use super::*;

fn refused(source: &str) -> bool {
    diagram(source).is_err()
}

#[test]
fn a_mindmap_keeps_its_shape_however_it_is_indented() {
    for kind in ["mindmap", "treemap-beta"] {
        let trees = ["  ", "   ", "    ", "\t"].map(|step| {
            let lines = [
                (1, "root"),
                (2, "A"),
                (2, "B"),
                (3, "b"),
                (4, "c"),
                (2, "C"),
            ];
            let mut text = format!("---\ntitle: x\n---\n%% words\n{kind}\n");
            for (depth, word) in lines {
                text += &format!("{}{word}\n\n", step.repeat(depth));
            }
            diagram(&text).unwrap().into_owned()
        });
        assert!(trees.iter().all(|tree| *tree == trees[0]), "{trees:?}");
        assert_eq!(
            trees[0],
            format!("{kind}\nroot\n  A\n  B\n    b\n      c\n  C")
        );
    }
    let map = diagram("mindmap\n    root\n        A\n        B\n        C").unwrap();
    let graph = mermaid_rs_renderer::parse_mermaid(&map).unwrap().graph;
    let depths: Vec<_> = graph.mindmap.nodes.iter().map(|node| node.level).collect();
    assert_eq!(depths, [0, 1, 1, 1]);
}

#[test]
fn a_diagram_that_would_be_misread_is_shown_as_written() {
    for (header, drawn, shown) in [
        (
            "sequenceDiagram",
            &[
                "A->>B: CO2 --> bicarbonate",
                "A->>+B: hi",
                "box Blue Lab",
                "Note over A: pH <- 7",
                "alt pH -> low",
                "pre-xray->>B: done",
                "activate pre-xray",
            ][..],
            &[
                "A-xB: lost",
                "A--xB: lost",
                "A-)B: later",
                "A--)B: later",
                "A<<->>B: both",
                "Boxer->>Ann: hello",
                "A->B: glucose --> pyruvate",
                "A->>B: pH <- 7",
            ][..],
        ),
        (
            "gantt",
            &[
                "Report :a1, 2026-01-01, 20d",
                "Work :b, after design, 1.5d",
                "title Plan: A, 1-2-3, 4-5-6",
                "dateFormat YYYY-MM-DD",
            ],
            &[
                "Report :a1, 2026-01-01, 2026-01-20",
                "Work :b, after Design, 1d",
                "Work :b, after a b, 1d",
                "Work :b, 01-02-2026, 1d",
            ],
        ),
        (
            "pie title Meal: lunch",
            &["\"Fat\" : 30", "Fat : 0.25", "title A: b", "showData"],
            &[
                "\"Fat\" : 30%",
                "Fat : -2",
                "Fat : 1,200",
                "Fat : 123456789",
            ],
        ),
        (
            "sankey-beta",
            &["Protein,Energy,30", "\"a, b\",c,2.5"],
            &["Protein,Energy,30%", "a,b,1,000", "a,b"],
        ),
        (
            "xychart-beta",
            &[
                "bar [5, 20.5]",
                "line \"Ann\" [1, 9]",
                "y-axis \"Marks\" 0 --> 100\nbar [1]",
            ],
            &["bar [0.1, 0.5]", "bar [5, n/a, 70]", "bar [-5, 20]"],
        ),
        (
            "radar-beta",
            &["axis A, B, C\ncurve Ann{1, 2, 3}"],
            &[
                "axis a[\"A\"], b[\"B\"]",
                "axis A\naxis B",
                "axis A, B\ncurve Ann{A: 1, B: 2}",
            ],
        ),
        (
            "stateDiagram-v2",
            &["note right of A: warm", "A --> B: note of it"],
            &["note right of A\nwarm\nend note"],
        ),
        (
            "timeline",
            &["2020 : first : second", "title Our section"],
            &[
                "section Week 1\n2020 : first",
                "2020 : first\n     : second",
            ],
        ),
        (
            "flowchart LR",
            &["A[\"costs $5\"] --> B"],
            &["A[\"$$2\\cdot3$$\"] --> B"],
        ),
    ] {
        for line in drawn {
            let source = format!("{header}\n{line}");
            assert_eq!(diagram(&source).as_deref(), Ok(&*source));
        }
        for line in shown {
            assert!(refused(&format!("{header}\n{line}")), "{header}: {line}");
        }
    }
}

#[test]
fn a_bar_beside_a_name_begins_and_ends_with_the_right_message() {
    let named = "sequenceDiagram\nparticipant A\nactor B as Bean";
    let source = format!("{named}\nA->>+B: hi\nB-->>-A: CO2 --> low\nA->>B: end");
    let read = diagram(&source).unwrap();
    let given = "sequenceDiagram\nParticipant A\nParticipant B as Bean";
    assert_eq!(
        read,
        format!("{given}\nactivate B\nA->>B: hi\ndeactivate B\nB-->>A: CO2 --> low\nA->>B: end")
    );
    let bars = |source: &str| {
        let graph = mermaid_rs_renderer::parse_mermaid(source).unwrap().graph;
        let bars = graph.sequence_activations.iter();
        let bars: Vec<_> = bars.map(|b| (b.participant.clone(), b.index)).collect();
        (graph.sequence_participants, bars)
    };
    let both = |first: &str, last: &str| vec![(first.to_owned(), 0), (last.to_owned(), 1)];
    let names = ["A", "B"].map(str::to_owned).to_vec();
    assert_eq!(bars(&read), (names.clone(), both("B", "B")));
    let unnamed = diagram("sequenceDiagram\nA->>+B: hi\nB-->>-A: yes").unwrap();
    assert_eq!(bars(&unnamed), (names, both("B", "B")));

    for lines in [
        "participant A\nparticipant B\nA->+B: x --> y",
        "participant \"A\"\nparticipant B\nB->>+\"A\": hi",
        "'A'-->>-B: hi",
    ] {
        assert!(refused(&format!("sequenceDiagram\n{lines}")), "{lines}");
    }
}

#[test]
fn a_title_the_package_leaves_out_is_known() {
    for (source, wanted) in [
        (
            "---\ntitle: Iron uptake # words\n---\nflowchart LR\nA --> B",
            Some("Iron uptake"),
        ),
        (
            "---\nconfig:\n  title: x\ntitle: \"Tea # 1\"\n---\nmindmap\n  title x",
            Some("Tea # 1"),
        ),
        ("---\ntitle: Tea\n---\npie title Lunch\n\"Fat\" : 30", None),
        ("---\ntitle: Tea\n---\ngantt\ntitle Plan", None),
        (
            "---\ntitle: Tea\n---\ngantt\nA :a, 2026-01-01, 2d",
            Some("Tea"),
        ),
        (
            "---\ntitle: Tea\n---\nsequenceDiagram\ntitle: Lab\nA->>B: hi",
            Some("Lab"),
        ),
        ("flowchart LR\ntitle Iron\nA --> B", Some("Iron")),
        ("flowchart LR\ntitle[Iron] --> B", None),
        ("C4Context\n  title Clinic", Some("Clinic")),
        ("flowchart LR\nA --> B", None),
        ("---\ntitle:\n---\nflowchart LR", None),
    ] {
        assert_eq!(title(source), wanted, "{source}");
    }
    assert_eq!(
        diagram("sequenceDiagram\ntitle pH -> low\nA->>B: hi").as_deref(),
        Ok("sequenceDiagram\nA->>B: hi")
    );
}

#[test]
fn a_diagram_past_any_real_one_is_shown_as_written() {
    let brackets = |deep: usize| format!("{}{}", "[".repeat(deep), "]".repeat(deep));
    assert!(!refused(&format!("flowchart LR\nA{}", brackets(4))));
    assert!(refused(&format!("flowchart LR\nA{}", brackets(65))));
    assert!(refused(&format!("%%{{init: {}}}%%\npie", brackets(65))));
    let groups = |deep: usize| format!("flowchart LR\n{}", "subgraph a\n".repeat(deep));
    assert!(!refused(&groups(9)) && refused(&groups(65)));

    for sign in ["||--o{", "||--|{", "}|..|{"] {
        let relations = format!("A {sign} B : has\n").repeat(80);
        assert!(!refused(&format!("erDiagram\n{relations}")), "{sign}");
    }
    assert!(refused(&format!("erDiagram\nA {}", "{".repeat(65))));

    let joined = |names: usize| vec!["a"; names].join("&");
    let arrows = |names: usize| format!("flowchart LR\n{0} --> {0}", joined(names));
    assert!(!refused(&arrows(8)) && refused(&arrows(50)));
    let lines = |line: &str, count: usize| format!("flowchart LR\n{}", line.repeat(count));
    for (line, many) in [
        ("A-->B\n", MOST_ARROWS + 1),
        ("A-->|x|B\n", MOST_WORDED + 1),
        ("A -- x --> B\n", MOST_WORDED + 1),
    ] {
        assert!(
            !refused(&lines(line, 40)) && refused(&lines(line, many)),
            "{line}"
        );
    }
    assert!(!refused(&lines("A --- B\n", MOST_WORDED + 1)));
    let talk = "A->>B: hi\n".repeat(MOST_ARROWS + 1);
    assert!(!refused(&format!("sequenceDiagram\n{talk}")));
    assert!(refused(&format!("gantt\n{}", "a\n".repeat(MOST_LINES))));

    assert!(!refused("block-beta\ncolumns 3\na b c"));
    assert!(refused("block-beta\ncolumns 201\na"));

    let held = "Boundary(a, \"One\") {\nBoundary(b, \"One\") {\n}\n}";
    assert!(!refused(&format!("C4Context\n{held}\nPerson(a, \"One\")")));
    for line in [
        "Boundary(global, \"x\") {\n}",
        "Boundary(a, \"x\") {\nSystem_Boundary('a', \"y\") {\n}\n}",
        "Boundary($type=\"x, y\", a) { Node(a, \"y\") {\n}\n}",
    ] {
        assert!(refused(&format!("C4Context\n{line}")), "{line}");
    }

    assert!(!refused("mindmap\n  root\n    B\n    B 12\n    C\n    C"));
    assert!(refused("mindmap\n  root\n    x\n    x\n    x_9"));
}

#[test]
fn a_formula_keeps_its_words_and_leaves_out_only_its_spacing() {
    for (source, wanted) in [
        (r"\textbf{Total energy}", r"\text{\textbf{Total energy}}"),
        (
            r"\textit{x} + \text{\textbf{a b}}",
            r"\textit{x} + \text{\textbf{a b}}",
        ),
        (r"\textrm{K_m value}", r"\textrm{K_m\ value}"),
        (r"a \\[6pt] b \\ [1.5 em] c", r"a \\ b \\ c"),
        (r"a \\ [H^+] \[2pt]", r"a \\ [H^+] \[2pt]"),
        (r"x=1 \tag{2a}", r"x=1 \qquad \tag{2a}"),
        (r"x=1 \tag{Eq 1}", r"x=1 \qquad \tag{\text{Eq 1}}"),
        (r"x=1 \tag*{\text{3'}}", r"x=1 \qquad \tag*{\text{3'}}"),
        (r"\{ é \}", r"\{ é \}"),
    ] {
        assert_eq!(formula(source).as_deref(), Ok(wanted), "{source}");
    }
    for source in [r"x = \rule{2cm}{0.4pt}", r"x \tag{\star}", r"x \tag3"] {
        assert!(formula(source).is_err(), "{source}");
    }
}

#[test]
fn a_formula_past_any_real_one_is_shown_as_written() {
    let above = |deep: usize| format!("{}x{}", r"\overset{".repeat(deep), "}{y}".repeat(deep));
    assert!(formula(&above(2)).is_ok() && formula(&above(8)).is_err());
    let arrow = |deep: usize| format!("{}x{}", r"\xrightarrow[".repeat(deep), "]{}".repeat(deep));
    assert!(formula(&arrow(2)).is_ok() && formula(&arrow(8)).is_err());
    let bare = r"\overset".repeat(8);
    assert!(formula(&bare).is_err());
    assert!(formula(&r"\overset{a}{b}".repeat(30)).is_ok());

    let begin = r"\begin{aligned}a&";
    let end = r"\end{aligned}";
    let nested = |deep: usize| format!("{}x{}", begin.repeat(deep), end.repeat(deep));
    assert!(formula(&nested(2)).is_ok() && formula(&nested(4)).is_err());
    assert!(formula(&nested(1).repeat(9)).is_ok());

    assert!(formula(&format!("{}{}", "&".repeat(9), r"\\".repeat(9))).is_ok());
    assert!(formula(&format!("{}{}", "&".repeat(150), r"\\".repeat(150))).is_err());
}
