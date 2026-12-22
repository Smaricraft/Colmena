// C-9100 in a line comment
/// C-9101 in a doc comment
#[must_use = "C-9102"]
#[test]
// C-9103 inside the attribute block
/// C-9104 also inside
fn c9105_from_the_name() {}

// C-9200 above the name
#[test]
fn c9201_after_comment() {}

// C-9106 already in the name
#[test]
fn c9106_and_c9107_twice() {}

#[test]
fn plain_name() {}
