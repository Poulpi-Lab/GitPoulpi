//! Create a repository (Init) starts where the terminal UI's does: on the folder GitPoulpi works in (the
//! repository on screen) until an Init of the session used another one, with Browse... right of it.

use crate::refs_ops_common;

use gitpoulpi_desktop::form_dialog::Tool;
use gpui_kit::TestAppContext;
use refs_ops_common::*;

#[gpui_kit::test]
fn init_starts_in_the_repository_folder_with_browse_beside_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_repository");
    wait_until(cx, "the Init form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    let f = form(cx);
    let (folder, beside) = f.read_with(cx, |f, cx| {
        (f.values(cx).text(0).to_string(), f.beside_labels(0))
    });
    assert_eq!(
        std::path::Path::new(&folder),
        repo.root(),
        "Initialize in starts on the repository on screen"
    );
    let browse = f.read_with(cx, |f, _| f.tool_label(Tool::Browse)).unwrap();
    assert_eq!(beside, [browse], "Browse... sits right of the folder");
}
