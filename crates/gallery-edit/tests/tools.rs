use gallery_edit::{Adjust, Tool};

#[test]
fn every_tool_reads_back_what_was_set() {
    for (n, t) in Tool::ALL.iter().enumerate() {
        let v = 0.1 * (n as f32 + 1.0) - 0.5;
        let a = Adjust::default().with(*t, v);
        assert_eq!(a.get(*t), v, "{t:?}");
        // and only that tool changed
        let others: Vec<f32> = Tool::ALL.iter().filter(|x| *x != t).map(|x| a.get(*x)).collect();
        assert!(others.iter().all(|x| *x == 0.0), "{t:?}");
    }
}

#[test]
fn nine_tools() {
    assert_eq!(Tool::ALL.len(), 9);
}
