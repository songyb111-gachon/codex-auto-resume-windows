use super::*;
use crate::ui::{
    Drawing, Pixels, Rect,
    access::{
        Access, Key, Node, Role, Said,
        document::{Content, Part},
        events::Tale,
    },
    text::{Reading, Setting, Style, Typesetter, Weight},
};
#[test]
fn provider_reads_whole_clusters_and_reports_only_movement() {
    let access = Access::new(0, 0, "ko").unwrap();
    let drawing = Drawing::new().unwrap();
    let t = Typesetter::new(&drawing, "ko", Reading::LeftToRight);
    let text = "한😀ab";
    let p = t
        .paragraph(
            text,
            &Setting::words(
                Style {
                    weight: Weight::Regular,
                    size: 12.,
                },
                150.,
            ),
        )
        .unwrap();
    let content = Rc::new(Content::new(p, false));
    let node = |caret| {
        let mut said = Said::new(Role::Edit, "Field");
        said.value = Value::Text(text.into(), Edit::Open);
        said.text = Some(Rc::new(Document {
            parts: vec![Part {
                start: 0,
                top: 0.,
                len: 5,
                content: content.clone(),
            }],
            selection: caret..caret,
            caret,
            origin: Point::default(),
            clip: Rect::new(0., 0., 150., 60.),
            scale: 1.,
        }));
        Node {
            key: Key(1),
            parent: None,
            said,
            at: Pixels::default(),
            shown: Pixels::default(),
            scroll: None,
        }
    };
    access.keep([node(0)], None);
    assert!(access.keep([node(0)], None).is_empty());
    assert_eq!(access.keep([node(3)], None), vec![Tale::Caret(Key(1))]);
    let p = access.shared.provider(Key(1));
    // SAFETY: our providers and ranges, called synchronously in this apartment.
    unsafe {
        let pattern: ITextProvider = p
            .GetPatternProvider(UIA_TextPatternId)
            .unwrap()
            .cast()
            .unwrap();
        let doc = pattern.DocumentRange().unwrap();
        assert_eq!(doc.GetText(-1).unwrap().to_string(), text);
        let other = doc.Clone().unwrap();
        assert!(doc.Compare(&other).unwrap().as_bool());
        doc.ExpandToEnclosingUnit(TextUnit_Character).unwrap();
        assert_eq!(doc.Move(TextUnit_Character, 1).unwrap(), 1);
        assert_eq!(doc.GetText(-1).unwrap().to_string(), "😀");
        assert!(!doc.Compare(&other).unwrap().as_bool());
        assert_eq!(
            doc.MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, 1)
                .unwrap(),
            1
        );
        assert_eq!(doc.GetText(-1).unwrap().to_string(), "😀a");
        access.close();
        assert!(doc.GetText(-1).is_err());
    }
}
