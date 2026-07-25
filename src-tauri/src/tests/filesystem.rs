use super::*;

#[test]
fn trash_move_moves_json_without_deleting_content() {
    let root = std::env::temp_dir().join(format!("sub2api-trash-test-{}", std::process::id()));
    let trash = root.join("废纸箱");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let source = root.join("auth.json");
    fs::write(
        &source,
        serde_json::to_string(&token_json("trash@example.com", "acct-trash")).unwrap(),
    )
    .unwrap();

    let summary = inner_move_auth_files_to_trash(TrashMoveRequest {
        paths: vec![source.display().to_string()],
        trash_dir: trash.display().to_string(),
    })
    .unwrap();

    let destination = PathBuf::from(summary.results[0].destination.as_ref().unwrap());
    assert_eq!(summary.moved, 1);
    assert!(!source.exists());
    assert!(destination.exists());
    assert!(destination.starts_with(&trash));

    let _ = fs::remove_dir_all(&root);
}
