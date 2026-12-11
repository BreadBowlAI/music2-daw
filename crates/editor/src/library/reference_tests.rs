use super::*;

const SOURCE: &str = r#"import { component, control } from "@m2/core";

const SOUND = {
  // How bright it is. Its kernel reads it once a block (PKG-14).
  tone: control.frac(0.5),
  /** The amp's level (VOX-20, VOX-28). */
  level: control.db(0),
  plain: control.frac(0),
};

export const a = component(
  {
    id: "a",
    controls: {
      ...SOUND,
      // Its own tone, said again: the first wins.
      tone: control.frac(0.2),
      ...(true ? {
        // How fast it wobbles (0 is none), in hertz.
        rate: control.hz(4),
      } : {}),
    },
  },
  () => 0,
);
"#;

// AGENT-36: a knob's line is the first sentence of the comment its property has, followed through
// a spread of what the file declares and either side of a choice; without rule ids, `//` or `*`.
#[test]
fn a_knobs_line_is_its_comments_first_sentence() {
    let line = SOURCE.lines().position(|l| l.contains("component(")).unwrap() + 1;
    let col = SOURCE.lines().nth(line - 1).unwrap().find("component(").unwrap() + 1;
    let said = comments(SOURCE, line, col);
    assert_eq!(said.get("tone").map(String::as_str), Some("How bright it is."), "{said:?}");
    assert_eq!(said.get("level").map(String::as_str), Some("The amp's level."), "{said:?}");
    assert_eq!(said.get("rate").map(String::as_str), Some("How fast it wobbles (0 is none), in hertz."), "{said:?}");
    assert_eq!(said.get("plain"), None, "{said:?}");
    // Another place in the file is no component() call: nothing.
    assert!(comments(SOURCE, 1, 1).is_empty());
}
