use super::*;

#[test]
fn excessive_action_arguments_are_rejected_before_normalization() {
    let token = format!(
        "controller_input{}",
        ":".repeat(MAX_FILE_BYTES as usize - 32)
    );
    assert_eq!(
        parse_actions(&token, 1).unwrap_err(),
        "line 1: action has too many arguments"
    );
    assert!(parse_actions("controller_input:a:0:0:0:0:1:screen:screen", 1).is_ok());
}

#[test]
fn malformed_public_sequence_length_cannot_panic_or_expand_packed_storage() {
    let sequence = Sequence {
        len: u8::MAX,
        ..Sequence::default()
    };
    assert_eq!(sequence.actions().len(), MAX_ACTIONS);
}
