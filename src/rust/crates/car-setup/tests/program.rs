//! The one-file Setup as cargo builds it, without an archive.

#[test]
fn the_built_setup_is_a_windows_program_even_before_it_reads_the_arguments() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_car-setup-carrier")).unwrap();
    let pe = u32::from_le_bytes(program[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&program[pe..pe + 4], b"PE\0\0");
    let subsystem = pe + 24 + 68;
    assert_eq!(
        &program[subsystem..subsystem + 2],
        &[2, 0],
        "a console opens before the first instruction"
    );
}

#[test]
fn the_linked_manifest_is_the_one_that_asks_for_no_more_than_the_users_rights() {
    let resource = include_bytes!(concat!(env!("OUT_DIR"), "/window.res"));
    let manifest = include_str!("../../car-installer/setup.manifest")
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");
    assert_eq!(
        resource
            .windows(manifest.len())
            .filter(|&w| w == manifest.as_bytes())
            .count(),
        1
    );
}
