/// Doc comment above the test.
#[test]
fn with_doc_comment() {}

#[test]
/// Doc comment between the attribute and the function.
fn doc_between_attribute_and_fn() {}

#[test]
#[ignore]
fn ignored_test() {}

#[ignore = "not today"]
#[test]
fn ignored_with_reason() {}

#[tokio::test(flavor = "multi_thread")]
async fn tokio_multi_thread() {}

#[tokio::test(
    flavor = "multi_thread"
)]
async fn tokio_multiline() {}

#[test]
async fn async_test() {}

#[test]
pub fn public_test() {}

#[test]
pub(crate) fn crate_test() {}

#[test]
pub(crate) async fn crate_async_test() {}

#[test] fn same_line_test() {}

#[test] #[ignore] fn same_line_ignored() {}

fn normal_function() {}

#[cfg(test)]
fn cfg_only_not_a_test() {}

#[test]
const NOT_A_FUNCTION: u8 = 1;

// not a test #[test]
fn commented_attribute_not_a_test() {}

mod tests {
    fn helper_inside_mod() {}

    #[test]
    fn inside_mod_tests() {}
}
