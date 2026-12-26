use super::*;

const OID: &str = "70f8391bfbf9d4c8a442f2ab0e4fd52ad9fed860";

#[test]
fn an_object_id_is_the_first_line_of_hex() {
    assert_eq!(object_id(&format!("{OID}\n")), Some(OID.to_owned()));
    assert_eq!(
        object_id(&format!("{}\n", "a".repeat(64))),
        Some("a".repeat(64))
    );
    assert_eq!(object_id(""), None);
    assert_eq!(object_id("main\n"), None);
    assert_eq!(object_id(&format!("{}\n", OID.to_uppercase())), None);
}

#[test]
fn merge_tree_gives_the_tree_and_each_conflict_once() {
    assert_eq!(
        merge_tree(&format!("{OID}\n")),
        Some((OID.to_owned(), vec![]))
    );
    assert_eq!(
        merge_tree(&format!(
            "{OID}\nb.txt\na.txt\nb.txt\n\nCONFLICT (content)\n"
        )),
        Some((OID.to_owned(), vec!["b.txt".to_owned(), "a.txt".to_owned()]))
    );
    assert_eq!(merge_tree("fatal\n"), None);
}

#[test]
fn porcelain_lines_are_counted() {
    assert_eq!(porcelain_count(""), 0);
    assert_eq!(porcelain_count(" M a\n?? b\n"), 2);
}

#[test]
fn the_worktree_list_keeps_each_branch() {
    let list = worktree_list(
        "worktree /work/demo\nHEAD 1\nbranch refs/heads/main\n\n\
         worktree /work/.dune-worktrees/demo/s_1\nHEAD 2\ndetached\n\n\
         worktree /work/.dune-worktrees/demo/s_2\nHEAD 3\nbranch refs/heads/dune/s_2\nlocked\n",
    );

    let branches: Vec<_> = list.iter().map(|tree| tree.branch.as_deref()).collect();

    assert_eq!(list.len(), 3);
    assert_eq!(list[0].path, PathBuf::from("/work/demo"));
    assert_eq!(branches, [Some("main"), None, Some("dune/s_2")]);
}

#[test]
fn empty_trees_and_attribute_blobs_are_read() {
    let listing = ":000000 100644 0000 aaaa A\0.gitattributes\0\
                   :000000 100644 0000 bbbb A\0a.gitattributes\0\
                   :000000 100644 0000 cccc A\0sub/.gitattributes\0";

    assert_eq!(attribute_blobs(listing), ["aaaa", "cccc"]);
    assert_eq!(attribute_blobs(""), Vec::<String>::new());
    assert_eq!(empty_tree("sha1").map(str::len), Some(40));
    assert_eq!(empty_tree("sha256").map(str::len), Some(64));
    assert_eq!(empty_tree("md5"), None);
}

#[test]
fn every_named_driver_is_found() {
    let drivers = driver_names(
        "# comment\n*.dat filter=a merge=b -diff\n[attr]evil diff=c filter=d\n\"x y\" text eol=lf\n",
    )
    .unwrap();

    let set = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();

    assert_eq!(drivers.filter, set(&["a", "d"]));
    assert_eq!(drivers.merge, set(&["b"]));
    assert_eq!(drivers.diff, set(&["c"]));
    assert_eq!(driver_names("").unwrap(), Drivers::default());
}

#[test]
fn a_driver_name_git_could_misread_is_refused() {
    for text in ["* filter=a=b", "* merge=a.b=c", "* diff=", "* filter=a\"b"] {
        assert!(driver_names(text).is_err(), "{text}");
    }
}

#[test]
fn only_space_tab_cr_and_lf_separate_attributes() {
    // As git's attribute parser: any other blank is part of the name, which is then refused.
    for blank in ['\u{b}', '\u{c}', '\u{a0}', '\u{2003}'] {
        let text = format!("*.txt filter=ev{blank}il\n");

        assert!(driver_names(&text).is_err(), "{blank:?}");
    }

    let drivers = driver_names("a\tfilter=x\r\nb merge=y").unwrap();

    assert!(drivers.filter.contains("x") && drivers.merge.contains("y"));
}
