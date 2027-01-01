use super::in_parallel;

#[test]
fn panics_of_several_threads_are_one_error_with_the_text_of_a_panic() {
    let broken = |_: &u8| -> u8 { panic!("the tree is broken") };
    let error = in_parallel(&[1, 2, 3, 4], broken).unwrap_err();
    assert_eq!(
        error.to_string(),
        "source inspection panicked: the tree is broken"
    );
}
