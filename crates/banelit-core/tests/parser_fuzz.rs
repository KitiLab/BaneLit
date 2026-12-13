use banelit_core::css::{InteractionState, cascade, parse_css, restyle_dirty};
use banelit_core::fx::Color;
use banelit_core::host::{Host, NativeHost, RecordingHost, ReplayHost};
use banelit_core::html::parse_html;

#[test]
fn parsers_never_panic_on_adversarial_inputs() {
    let inputs = [
        "",
        "<",
        "</",
        "<>",
        "<!--",
        "<!doctype",
        "<div",
        "<div a=\"",
        "<div a='",
        "<style>",
        "<style>div {</style>",
        "<div><span></div></span>",
        "&unknown;",
        "&;",
        "<div>&amp;</div>",
        "/* unclosed",
        "div { color: ; }",
        "div > > p { width: 10px; }",
        "div..a##b::hover { }",
        "* { margin: 1px 2px 3px 4px 5px; }",
        "div { width: 99999999999999999999px; }",
        "div { color: rgba(1, 2, 3, 0.5); }",
        "div { color: #zzzzzz; }",
    ];
    for s in inputs {
        let _ = parse_html("fuzz.html", s);
        let _ = parse_css("fuzz.css", s, 1);
    }

    // Deterministic pseudo-random byte-stream stress (xorshift)
    let mut state = 0x1234_5678_9ABC_DEF0u64;
    let alphabet = b"<>\"'=/;:{}().#*- 0123px%divspan\n\t&;";
    for _ in 0..500 {
        let len = (state % 64) as usize;
        let mut s = String::with_capacity(len);
        for _ in 0..len {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let ch = alphabet[(state as usize) % alphabet.len()] as char;
            s.push(ch);
        }
        let _ = parse_html("stress.html", &s);
        let _ = parse_css("stress.css", &s, 1);
    }
}

#[test]
fn dom_mutation_restyle_and_host_replay() {
    let mut doc = parse_html(
        "m.html",
        "<html><head><style>.red { color: red; } .blue { color: blue; }</style></head><body><div id=\"x\" class=\"red\">hi</div></body></html>",
    )
    .unwrap();
    let sheet = parse_css("m.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
    let mut styles = cascade(&doc, &[sheet.clone()], &InteractionState::default());
    doc.clear_all_dirty();

    let x = doc.get_element_by_id("x").unwrap();
    assert_eq!(styles[x.0].color, Color::rgb(255, 0, 0));

    doc.remove_class(x, "red");
    doc.add_class(x, "blue");
    restyle_dirty(&doc, &[sheet], &InteractionState::default(), &mut styles);
    assert_eq!(styles[x.0].color, Color::rgb(0, 0, 255));

    let mut rec = RecordingHost::new(NativeHost::new(42));
    let t0 = rec.now_ms();
    let r0 = rec.rand_u64();
    let mut replay = ReplayHost::new(rec.events.clone());
    assert_eq!(replay.now_ms(), t0);
    assert_eq!(replay.rand_u64(), r0);
}
