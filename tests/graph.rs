use std::{path::Path, process::Command, rc::Rc};

use jiff::{
    civil::{date, Date},
    tz::TimeZone,
    Timestamp, ToSpan,
};
use ysgit::{color, git, graph};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const OUTPUT_DIR: &str = "./out/graph";
const SNAPSHOT_DIR: &str = "./tests/graph";

#[test]
fn straight_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    let mut base_date = date(2024, 1, 1);
    for i in 1..=100 {
        let msg = &format!("{i:03}");
        let date = &base_date.to_string();
        git.commit(msg, date);
        base_date = base_date.checked_add(1.day()).unwrap();
    }

    git.log();

    let options = &[GenerateGraphOption::new(
        "straight_001",
        git::SortCommit::Chronological,
    )];

    copy_git_dir(repo_path, "straight_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout("master");
    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.checkout_b("20");
    git.commit("021", "2024-02-02");

    git.checkout("master");
    git.checkout_b("30");
    git.commit("031", "2024-02-03");

    git.checkout("master");
    git.checkout_b("40");
    git.commit("041", "2024-02-04");

    git.checkout("master");
    git.checkout_b("50");
    git.commit("051", "2024-02-05");

    git.checkout("10");
    git.commit("012", "2024-02-06");

    git.checkout("20");
    git.commit("022", "2024-02-07");

    git.checkout("30");
    git.commit("032", "2024-02-08");

    git.checkout("40");
    git.commit("042", "2024-02-09");

    git.checkout("50");
    git.commit("052", "2024-02-10");

    git.checkout("master");
    git.merge(&["10"], "2024-03-01");
    git.merge(&["20"], "2024-03-02");
    git.merge(&["30"], "2024-03-03");
    git.merge(&["40"], "2024-03-04");
    git.merge(&["50"], "2024-03-05");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_001_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_001_topo", git::SortCommit::Topological),
        GenerateGraphOption::new("branch_001_max_count", git::SortCommit::Chronological)
            .with_max_count(10),
        // parent 沒載入的長線只畫 `↓`，沒有 `↑`。
        GenerateGraphOption::new("branch_001_max_count_trunc", git::SortCommit::Chronological)
            .with_max_count(10)
            .with_truncate(3),
    ];

    copy_git_dir(repo_path, "branch_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_002() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout("master");
    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.checkout_b("20");
    git.commit("021", "2024-02-02");

    git.checkout_b("30");
    git.commit("031", "2024-02-03");

    git.checkout("10");
    git.commit("012", "2024-02-04");

    git.checkout("20");
    git.commit("022", "2024-02-05");

    git.checkout("10");
    git.checkout_b("40");
    git.commit("041", "2024-02-06");

    git.checkout("20");
    git.checkout_b("50");
    git.commit("51", "2024-02-07");

    git.checkout("30");
    git.commit("032", "2024-02-08");

    git.checkout("master");
    git.merge(&["40"], "2024-03-01");

    git.checkout("20");
    git.commit("023", "2024-03-02");

    git.checkout("master");
    git.merge(&["20"], "2024-03-03");

    git.checkout("10");
    git.commit("013", "2024-03-04");

    git.checkout("master");
    git.merge(&["10"], "2024-03-05");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_002_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_002_topo", git::SortCommit::Topological),
        GenerateGraphOption::new("branch_002_max_count", git::SortCommit::Chronological)
            .with_max_count(5),
    ];

    copy_git_dir(repo_path, "branch_002");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_003() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.checkout_b("20");
    git.checkout_b("30");

    git.checkout("master");
    git.commit("002", "2024-01-02");

    git.checkout("10");
    git.commit("011", "2024-02-01");
    git.commit("012", "2024-02-02");

    git.checkout("20");
    git.commit("021", "2024-02-03");

    git.checkout("30");
    git.commit("031", "2024-02-04");

    git.checkout("20");
    git.commit("022", "2024-02-05");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_003_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_003_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "branch_003");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_004() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.merge(&["10"], "2024-02-02");

    git.checkout_b("20");
    git.commit("021", "2024-02-03");

    git.checkout("master");
    git.merge(&["20"], "2024-02-04");

    git.commit("002", "2024-02-05");

    git.checkout_b("30");
    git.checkout_b("40");
    git.checkout_b("50");

    git.checkout("30");
    git.commit("031", "2024-03-01");

    git.checkout("40");
    git.commit("041", "2024-03-02");

    git.checkout("50");
    git.commit("051", "2024-03-03");

    git.checkout("master");
    git.merge(&["40"], "2024-03-04");

    git.checkout_b("60");
    git.commit("061", "2024-04-01");

    git.checkout("50");
    git.commit("052", "2024-04-02");

    git.checkout("30");
    git.commit("032", "2024-04-03");

    git.checkout("master");
    git.commit("003", "2024-04-04");

    git.merge(&["30"], "2024-04-05");
    git.merge(&["50"], "2024-04-06");
    git.merge(&["60"], "2024-04-07");

    git.checkout_b("70");
    git.commit("071", "2024-05-01");

    git.checkout_b("80");
    git.commit("081", "2024-05-02");

    git.checkout("master");
    git.commit("004", "2024-05-03");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_004_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_004_topo", git::SortCommit::Topological),
        GenerateGraphOption::new("branch_004_trunc", git::SortCommit::Chronological)
            .with_truncate(3)
            .with_cells(),
    ];

    copy_git_dir(repo_path, "branch_004");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_005() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");

    git.checkout("master");
    git.commit("002", "2024-01-02");

    git.checkout("10");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.commit("003", "2024-02-02");

    git.checkout_b("20");

    git.checkout("master");
    git.merge(&["10"], "2024-03-01");

    git.checkout("20");
    git.commit("021", "2024-03-02");

    git.checkout("master");
    git.merge(&["20"], "2024-03-03");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_005_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_005_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "branch_005");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_006() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");

    git.checkout("master");
    git.commit("002", "2024-01-02");

    git.checkout("10");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.commit("003", "2024-02-02");

    git.checkout_b("20");

    git.checkout("master");
    git.checkout_b("30");

    git.checkout("master");
    git.merge(&["10"], "2024-03-01");

    git.checkout("20");
    git.commit("021", "2024-03-02");

    git.checkout("master");
    git.merge(&["20"], "2024-03-03");

    git.checkout("30");
    git.commit("031", "2024-03-04");

    git.checkout("master");
    git.merge(&["30"], "2024-03-05");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_006_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_006_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "branch_006");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_007() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.merge(&["10"], "2024-02-02");

    git.checkout_b("20");
    git.commit("021", "2024-02-03");

    git.checkout("master");
    git.merge(&["20"], "2024-02-04");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_007_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_007_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "branch_007");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_008() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");

    git.checkout("master");
    git.commit("002", "2024-01-02");

    git.checkout("10");
    git.commit("011", "2024-04-01");

    git.checkout("master");
    git.commit("003", "2024-02-01");

    git.checkout_b("20");

    git.checkout("master");
    git.merge(&["10"], "2024-03-01");

    git.checkout("20");
    git.commit("021", "2024-03-01");

    git.checkout("master");
    git.merge(&["20"], "2024-03-02");

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_008_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_008_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "branch_008");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_009_abc() -> TestResult {
    branch_009(
        ["branch_009_abc_chrono", "branch_009_abc_topo"],
        &["a", "b", "c"],
    )
}

#[test]
fn branch_009_unmerged_b() -> TestResult {
    branch_009(
        ["branch_009_unmerged_b_chrono", "branch_009_unmerged_b_topo"],
        &["a", "c"],
    )
}

/// upstream branch_009：交錯進行的 feature 依序 merge，或留一條不 merge。
fn branch_009(names: [&'static str; 2], merge_order: &[&str]) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);
    let mut date = date(2024, 1, 1);
    let mut next_date = || {
        let result = date.to_string();
        date = date.checked_add(1.day()).unwrap();
        result
    };

    git.init();
    git.commit("Initial commit", &next_date());

    for branch in ["a", "b", "c"] {
        git.checkout("master");
        git.checkout_b(branch);
        git.commit(&format!("Start {branch}"), &next_date());
    }

    git.checkout("master");
    git.commit("Update main", &next_date());

    for branch in ["b", "a", "c"] {
        git.checkout(branch);
        git.commit(&format!("Continue {branch}"), &next_date());
    }

    git.checkout("master");
    for branch in merge_order {
        git.merge(&[branch], &next_date());
    }

    git.log();

    let [chrono, topo] = names;
    let options = &[
        GenerateGraphOption::new(chrono, git::SortCommit::Chronological),
        GenerateGraphOption::new(topo, git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, chrono.trim_end_matches("_chrono"));

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.checkout_b("20");
    git.commit("021", "2024-02-02");

    git.checkout("master");
    git.checkout_b("30");
    git.commit("031", "2024-02-03");

    git.checkout("10");
    git.commit("012", "2024-02-04");

    git.checkout("20");
    git.merge(&["10"], "2024-03-01");

    git.checkout("30");
    git.merge(&["10"], "2024-03-02");

    git.checkout("20");
    git.commit("022", "2024-03-03");

    git.checkout_b("40");
    git.commit("041", "2024-03-04");

    git.checkout("10");
    git.merge(&["20"], "2024-03-05");

    git.checkout("30");
    git.commit("032", "2024-03-06");

    git.checkout("10");
    git.merge(&["30"], "2024-03-07");

    git.checkout("40");
    git.merge(&["10"], "2024-03-08");

    git.checkout("master");
    git.merge(&["10"], "2024-03-09");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_001_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_001_topo", git::SortCommit::Topological),
        GenerateGraphOption::new("merge_001_head_col", git::SortCommit::Chronological)
            .with_head_col(),
    ];

    copy_git_dir(repo_path, "merge_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_002() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.commit("011", "2024-02-01");
    git.commit("012", "2024-02-02");

    git.checkout("master");
    git.checkout_b("20");
    git.commit("021", "2024-02-03");
    git.commit("022", "2024-02-04");

    git.checkout("master");
    git.checkout_b("30");
    git.commit("031", "2024-02-05");
    git.commit("032", "2024-02-06");

    git.checkout_b("40");
    git.commit("041", "2024-02-07");

    git.checkout("20");
    git.merge(&["10", "30"], "2024-03-01");

    git.checkout("master");
    git.merge(&["40"], "2024-03-02");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_002_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_002_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_002");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_003() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10a");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.checkout_b("20");
    git.commit("021", "2024-02-02");

    git.checkout("master");
    git.checkout_b("30");
    git.commit("031", "2024-02-03");

    git.checkout("10a");
    git.checkout_b("10b");
    git.checkout("10a");
    git.commit("012", "2024-02-04");

    git.checkout("20");
    git.merge(&["10a"], "2024-03-01");

    git.checkout("30");
    git.merge(&["10b"], "2024-03-02");

    git.checkout("master");
    git.merge(&["10a"], "2024-04-01");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_003_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_003_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_003");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_004() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10a");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.checkout_b("20");
    git.commit("021", "2024-02-02");

    git.checkout("master");
    git.checkout_b("30");
    git.commit("031", "2024-02-03");

    git.checkout("master");
    git.checkout_b("40");
    git.commit("041", "2024-02-04");

    git.checkout("10a");
    git.checkout_b("10c");

    git.checkout("10a");
    git.commit("012", "2024-02-05");

    git.checkout_b("10b");
    git.checkout("10a");
    git.commit("013", "2024-02-06");

    git.checkout("20");
    git.merge(&["10a"], "2024-03-01");

    git.checkout("30");
    git.merge(&["10b"], "2024-03-02");

    git.checkout("40");
    git.merge(&["10c"], "2024-03-03");

    git.checkout("master");
    git.merge(&["10a"], "2024-04-01");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_004_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_004_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_004");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_005() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.checkout_b("20");
    git.commit("021", "2024-02-02");

    git.checkout("10");
    git.commit("012", "2024-02-03");

    git.checkout("master");
    git.merge(&["10"], "2024-03-01");

    git.checkout_b("30");
    git.commit("031", "2024-04-01");
    git.commit("032", "2024-04-02");

    git.checkout("master");
    git.commit("002", "2024-04-03");

    git.checkout_b("40");
    git.commit("041", "2024-05-01");

    git.checkout("master");
    git.merge(&["40"], "2024-05-02");

    git.checkout_b("50");
    git.checkout_b("60");

    git.checkout("50");
    git.commit("051", "2024-06-01");

    git.checkout("60");
    git.commit("061", "2024-06-02");

    git.checkout("master");
    git.merge(&["60"], "2024-06-03");

    git.checkout("master");
    git.merge(&["30"], "2024-06-04");

    git.checkout("master");
    git.merge(&["20"], "2024-06-05");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_005_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_005_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_005");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_006() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.checkout("master");
    git.checkout_b("20");
    git.commit("021", "2024-02-02");

    git.merge(&["10"], "2024-03-02");

    git.checkout("10");
    git.commit("012", "2024-03-01");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_006_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_006_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_006");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_007() -> TestResult {
    // upstream merge_007：merge 繞路要避開時間序中不相關的 commit
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("feature");
    git.commit("Start feature", "2024-01-04");

    git.checkout("master");
    git.commit("Update base", "2024-01-02");

    git.checkout_b("integration");
    git.commit("Start integration", "2024-01-03");

    git.checkout("master");
    git.checkout_b("topic");
    git.commit("Add topic change", "2024-01-05");

    git.checkout("feature");
    git.merge(&["master"], "2024-01-06");

    git.checkout("integration");
    git.merge(&["topic"], "2024-01-07");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_007_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_007_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_007");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_008() -> TestResult {
    // upstream merge_008：merge 繞路優先用不相關分支線前的空欄
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("feature");
    git.commit("Start feature", "2024-01-05");

    git.checkout("master");
    git.checkout_b("support");
    git.commit("Add support change", "2024-01-04");

    git.checkout("master");
    git.commit("Update base", "2024-01-02");

    git.checkout_b("topic");
    git.commit("Start topic", "2024-01-03");
    git.commit("Continue topic", "2024-01-07");

    git.checkout_b("review");
    git.commit("Review topic", "2024-01-08");

    git.checkout("feature");
    git.merge(&["master"], "2024-01-06");
    git.commit("Continue feature", "2024-01-09");

    git.checkout("topic");
    git.merge(&["support"], "2024-01-10");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_008_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_008_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_008");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_009() -> TestResult {
    // upstream primary_branch_002：繞路用主線旁的空欄（此處不帶 primary_branch，只驗 graph 結構）
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("base");
    git.commit("Update base", "2024-01-02");

    git.checkout_b("topic");
    git.commit("Add topic change", "2024-01-03");

    git.checkout("master");
    git.checkout_b("work");
    git.commit("Start feature", "2024-01-04");
    git.merge(&["base"], "2024-01-05");

    git.checkout("master");
    git.commit("Update primary", "2024-01-06");

    git.checkout_b("join");
    git.merge(&["work", "topic"], "2024-01-07");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_009_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_009_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_009");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_010_open() -> TestResult {
    merge_010(["merge_010_open_chrono", "merge_010_open_topo"], false)
}

#[test]
fn merge_010_merged() -> TestResult {
    merge_010(["merge_010_merged_chrono", "merge_010_merged_topo"], true)
}

/// upstream merge_011（不是 upstream merge_010）：一條 feature 在其他 PR 落地後
/// 反覆 sync main，最後可選擇 merge 回去。
fn merge_010(names: [&'static str; 2], merge_feature: bool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);
    let mut date = date(2024, 1, 1);
    let mut next_date = || {
        let result = date.to_string();
        date = date.checked_add(1.day()).unwrap();
        result
    };

    git.init();
    git.commit("Initial commit", &next_date());
    git.checkout_b("feature");
    git.commit("Start feature", &next_date());

    for round in 1..=3 {
        let topic = format!("topic-{round}");
        git.checkout("master");
        git.checkout_b(&topic);
        git.commit(&format!("Topic {round}"), &next_date());

        git.checkout("feature");
        git.commit(&format!("Feature work {round}"), &next_date());

        git.checkout("master");
        git.merge(&[&topic], &next_date());
        git.branch_d(&topic);

        git.checkout("feature");
        git.merge(&["master"], &next_date());
        git.commit(&format!("After sync {round}"), &next_date());
    }

    if merge_feature {
        git.checkout("master");
        git.merge(&["feature"], &next_date());
    }

    git.log();

    let [chrono, topo] = names;
    let options = &[
        GenerateGraphOption::new(chrono, git::SortCommit::Chronological),
        GenerateGraphOption::new(topo, git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, chrono.trim_end_matches("_chrono"));

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn stash_001() -> TestResult {
    // 測試案例：有多個 stash，最近一筆 commit 是普通 commit
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.stash("2024-01-03");

    git.commit("003", "2024-01-04");

    git.stash("2024-01-05");

    git.commit("004", "2024-01-06");

    git.checkout_b("10");
    git.checkout("master");

    git.commit("005", "2024-01-07");
    git.commit("006", "2024-01-08");

    git.checkout("10");
    git.stash("2024-01-09");

    git.checkout("master");
    git.commit("007", "2024-01-10");

    let options = &[
        GenerateGraphOption::new("stash_001_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("stash_001_topo", git::SortCommit::Topological),
        GenerateGraphOption::new("stash_001_head_col", git::SortCommit::Chronological)
            .with_head_col(),
    ];

    copy_git_dir(repo_path, "stash_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn stash_002() -> TestResult {
    // 測試案例：有多個 stash，最近一筆 commit 是 stash
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.stash("2024-01-03");

    git.commit("003", "2024-01-04");

    git.stash("2024-01-05");

    git.commit("004", "2024-01-06");

    git.checkout_b("10");
    git.checkout("master");

    git.commit("005", "2024-01-07");
    git.commit("006", "2024-01-08");

    git.checkout("10");
    git.stash("2024-01-09");

    let options = &[
        GenerateGraphOption::new("stash_002_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("stash_002_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "stash_002");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn stash_003() -> TestResult {
    // 測試案例：無法從任何分支到達的 stash
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-02-01");

    git.stash("2024-02-02");

    git.checkout("master");
    git.commit("003", "2024-03-01");

    git.branch_d("10");

    let options = &[
        GenerateGraphOption::new("stash_003_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("stash_003_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "stash_003");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn stash_004() -> TestResult {
    // 測試案例：同一個 commit 上有多個 stash
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.stash("2024-02-01");
    git.stash("2024-02-02");
    git.stash("2024-02-03");

    git.commit("003", "2024-03-01");

    let options = &[
        GenerateGraphOption::new("stash_004_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("stash_004_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "stash_004");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn orphan_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_orphan("o1");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");

    git.checkout("o1");
    git.commit("012", "2024-01-05");

    git.checkout("master");
    git.commit("004", "2024-01-06");

    git.checkout_orphan("o2");
    git.commit("021", "2024-01-07");
    git.commit("022", "2024-01-08");

    git.log();

    let options = &[
        GenerateGraphOption::new("orphan_001_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("orphan_001_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "orphan_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn orphan_002() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("010");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.merge(&["010"], "2024-01-04");

    git.commit("003", "2024-02-01");

    git.checkout_orphan("o1");
    git.commit("021", "2024-02-02");
    git.commit("022", "2024-02-03");

    git.checkout("master");
    git.commit("004", "2024-02-04");
    git.commit("005", "2024-02-05");

    git.log();

    let options = &[
        GenerateGraphOption::new("orphan_002_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("orphan_002_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "orphan_002");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn head_001() -> TestResult {
    // 測試案例：detached HEAD
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");
    git.commit("012", "2024-01-04");

    let hash = git.rev_parse_head();

    git.checkout("master");
    git.commit("003", "2024-01-05");
    git.commit("004", "2024-01-06");

    git.checkout(hash.as_str());
    git.branch_d("10");

    git.log();

    let options = &[
        GenerateGraphOption::new("head_001_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("head_001_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "head_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn complex_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");

    git.checkout_b("10");
    git.checkout_b("20");

    git.checkout("master");
    git.commit("002", "2024-01-02");

    git.checkout("20");
    git.commit("021", "2024-02-01");

    git.checkout("10");
    git.commit("011", "2024-02-02");
    git.commit("012", "2024-02-03");

    git.checkout("master");
    git.checkout_b("30");
    git.commit("031", "2024-02-04");

    git.checkout("10");
    git.commit("013", "2024-03-01");

    git.checkout_b("40");

    git.checkout("20");
    git.merge(&["10"], "2024-03-02");
    git.commit("022", "2024-03-03");

    git.checkout("master");
    git.merge(&["30"], "2024-03-03");
    git.commit("003", "2024-03-04");

    git.checkout("40");
    git.merge(&["master"], "2024-04-01");
    git.commit("041", "2024-04-02");

    git.checkout("master");
    git.merge(&["40"], "2024-04-03");

    git.checkout("20");
    git.checkout_b("50");

    git.checkout("20");
    git.commit("023", "2024-05-01");
    git.commit("024", "2024-05-02");

    git.checkout("50");
    git.merge(&["20"], "2024-05-03");
    git.commit("051", "2024-05-04");

    git.checkout("20");
    git.merge(&["50"], "2024-05-05");

    git.checkout("30");
    git.commit("032", "2024-06-01");

    git.checkout("20");
    git.commit("025", "2024-06-02");

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_001_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_001_topo", git::SortCommit::Topological),
        GenerateGraphOption::new("complex_001_trunc", git::SortCommit::Chronological)
            .with_truncate(3)
            .with_cells(),
        // HEAD（025）的 first-parent 鏈不截斷。
        GenerateGraphOption::new("complex_001_trunc_head", git::SortCommit::Chronological)
            .with_head()
            .with_truncate(3),
        GenerateGraphOption::new("complex_001_overflow", git::SortCommit::Chronological)
            .with_max_cols(3)
            .with_cells(),
    ];

    copy_git_dir(repo_path, "complex_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn complex_002() -> TestResult {
    // upstream complex_003：多條 sync merge 的繞路不可穿過 commit，欄位要合理重用
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();
    let date = |day: u32| format!("2024-01-{day:02}");

    git.commit("Initial commit", &date(1));

    for feature in 1..=4 {
        git.checkout("master");
        git.checkout_b(&format!("feature-{feature}"));
        git.commit(&format!("Start feature {feature}"), &date(12 - feature));
    }

    git.checkout("master");
    git.checkout_b("support");
    git.commit("Add support change", &date(7));

    git.checkout("master");
    for base in 1..=4 {
        git.commit(&format!("Update base {base}"), &date(base + 1));
        git.checkout_b(&format!("base-{base}"));
        git.checkout("master");
    }

    git.checkout_b("topic");
    git.commit("Start topic", &date(6));
    git.commit("Continue topic", &date(16));

    for review in 1..=4 {
        git.checkout("topic");
        git.checkout_b(&format!("review-{review}"));
        git.commit(&format!("Review topic {review}"), &date(21 - review));
    }

    for feature in 1..=4 {
        git.checkout(&format!("feature-{feature}"));
        git.merge(&[&format!("base-{}", 5 - feature)], &date(16 - feature));
        git.commit(&format!("Continue feature {feature}"), &date(25 - feature));
    }

    git.checkout("topic");
    git.merge(&["support"], &date(25));

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_002_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_002_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "complex_002");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn complex_003() -> TestResult {
    // upstream complex_004：短命的 PR 在兩條持續中的 feature branch 之間重用欄位
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);
    let mut date = date(2024, 1, 1);
    let mut next_date = || {
        let result = date.to_string();
        date = date.checked_add(1.day()).unwrap();
        result
    };

    git.init();
    git.commit("Initial commit", &next_date());

    for branch in ["feature-a", "feature-b"] {
        git.checkout("master");
        git.checkout_b(branch);
        git.commit(&format!("Start {branch}"), &next_date());
    }

    git.checkout("master");
    git.commit("Update main", &next_date());

    for round in 1..=3 {
        let topic = format!("topic-{round}");
        git.checkout("master");
        git.checkout_b(&topic);
        git.commit(&format!("Start topic {round}"), &next_date());

        git.checkout("feature-a");
        git.commit(&format!("Feature a work {round}"), &next_date());

        git.checkout(&topic);
        git.commit(&format!("Finish topic {round}"), &next_date());
        git.checkout("master");
        git.merge(&[&topic], &next_date());
        git.branch_d(&topic);

        // feature b 停一輪，等更多工作落地後再繼續
        if round != 2 {
            git.checkout("feature-b");
            git.commit(&format!("Feature b work {round}"), &next_date());
        }
    }

    git.log();

    // max_count 版本切在不同列上的 merge parent 與仍在進行的 feature 線
    let options = &[
        GenerateGraphOption::new("complex_003_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new(
            "complex_003_chrono_max_count_2",
            git::SortCommit::Chronological,
        )
        .with_max_count(2),
        GenerateGraphOption::new(
            "complex_003_chrono_max_count_3",
            git::SortCommit::Chronological,
        )
        .with_max_count(3),
        GenerateGraphOption::new(
            "complex_003_chrono_max_count_6",
            git::SortCommit::Chronological,
        )
        .with_max_count(6),
        GenerateGraphOption::new("complex_003_topo", git::SortCommit::Topological),
        GenerateGraphOption::new("complex_003_topo_max_count_2", git::SortCommit::Topological)
            .with_max_count(2),
        GenerateGraphOption::new("complex_003_topo_max_count_3", git::SortCommit::Topological)
            .with_max_count(3),
        GenerateGraphOption::new("complex_003_topo_max_count_6", git::SortCommit::Topological)
            .with_max_count(6),
    ];

    copy_git_dir(repo_path, "complex_003");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// 測試 lane 引擎的 HEAD 欄位保留分支（`reserve_head_col`）。
/// 這需要一個專門設計的 repo：上面既有的 repo 全都以 HEAD *就是*
/// 最新 commit 收尾，這會讓保留欄無論如何都收斂回第 0 欄（見
/// `graph::lanes` 模組文件第 1 條——col 0 只在 HEAD 落地之前是禁區，
/// 所以如果 HEAD 在最上面一列，就沒有東西需要保留了）。這個 repo
/// 則是刻意讓 HEAD 停在一個沒有子節點、且*不是*最新 commit 的分支
/// 尖端，並帶有具名 ref（`head_has_named_ref` 必須為 true），讓保留
/// 機制真正啟動。
#[test]
fn reserve_col_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");

    git.checkout("10");

    git.log();

    let options = &[
        GenerateGraphOption::new("reserve_col_001_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("reserve_col_001_head_col", git::SortCommit::Chronological)
            .with_head_col(),
    ];

    copy_git_dir(repo_path, "reserve_col_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// remote-only commit：`origin/master` 上有一個把 `10` merge 進來的
/// merge（`004`）與其後的 `005`，`origin/20` 從 `001` 分出 `021`。這三個
/// 從本地 ref 都走不到，隱藏 remote refs 時由 filtered graph 拿掉。
fn build_remote_only_001(git: &GitRepository) {
    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");

    git.checkout_b("tmp");
    git.merge(&["10"], "2024-01-05");
    git.commit("005", "2024-01-06");
    git.update_remote_ref("master", "HEAD");

    git.checkout("master");
    git.branch_d("tmp");
    git.commit("006", "2024-01-07");

    git.checkout_b("tmp2");
    git.run(&["reset", "--hard", "HEAD~3"], "");
    git.commit("021", "2024-01-08");
    git.update_remote_ref("20", "HEAD");

    git.checkout("master");
    git.branch_d("tmp2");
}

#[test]
fn remote_only_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);
    build_remote_only_001(git);
    git.log();

    let options = &[
        GenerateGraphOption::new("remote_only_001_chrono", git::SortCommit::Chronological)
            .with_head(),
        GenerateGraphOption::new("remote_only_001_filtered", git::SortCommit::Chronological)
            .with_head()
            .with_filtered()
            .with_cells(),
        GenerateGraphOption::new(
            "remote_only_001_filtered_topo",
            git::SortCommit::Topological,
        )
        .with_head()
        .with_filtered(),
    ];

    copy_git_dir(repo_path, "remote_only_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// remote-only BFS 的結果：只釘「哪些 commit 是 remote-only」，跟 graph 怎麼畫無關。
#[test]
fn remote_only_001_commits() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);
    build_remote_only_001(git);

    let repository = git::Repository::load(repo_path, git::SortCommit::Chronological, None)?;
    let remote_only = ysgit::find_remote_only_commits(&repository);

    let mut subjects: Vec<String> = remote_only
        .iter()
        .map(|raw| repository.all_commits()[raw].subject.clone())
        .collect();
    subjects.sort();
    assert_eq!(subjects, ["005", "021", "Merge branch '10' into tmp"]);

    Ok(())
}

/// HEAD 保留欄，且 HEAD 上方有 merge：HEAD 停在 `10` 的 `011`，master 之後
/// 才把 `20` merge 進來。
#[test]
fn head_merge_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");

    git.checkout_b("20");
    git.commit("021", "2024-01-05");

    git.checkout("master");
    git.commit("004", "2024-01-06");
    git.merge(&["20"], "2024-01-07");

    git.checkout("10");

    git.log();

    let options = &[
        GenerateGraphOption::new("head_merge_001_chrono", git::SortCommit::Chronological)
            .with_head(),
        GenerateGraphOption::new("head_merge_001_head_col", git::SortCommit::Chronological)
            .with_head_col(),
    ];

    copy_git_dir(repo_path, "head_merge_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// HEAD 本身就是上方一個 merge 的第二個 parent（不是被別的分支間接指到）：
/// `master` 把 `10` merge 進來之後，HEAD 停在 `10` 的尖端，也就是那個 merge
/// commit 的 second parent。
#[test]
fn head_merge_002() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");
    git.merge(&["10"], "2024-01-05");

    git.checkout("10");

    git.log();

    let options = &[
        GenerateGraphOption::new("head_merge_002_chrono", git::SortCommit::Chronological)
            .with_head(),
        GenerateGraphOption::new("head_merge_002_head_col", git::SortCommit::Chronological)
            .with_head_col(),
    ];

    copy_git_dir(repo_path, "head_merge_002");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// HEAD 保留欄，HEAD 的 first-parent 後代領先 HEAD 1 個 commit（例如 fetch
/// 之後 origin/main 領先 main 1 個）：領先的那個 commit 不能因為它的 parent
/// 是 HEAD 就被錯誤地放行到 col 0——col 0 在 HEAD 落地之前只留給 HEAD 自己，
/// 這條領先的線收斂進 HEAD 那一列才轉進 col 0。
#[test]
fn head_behind_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("ahead");
    git.commit("003", "2024-01-03");

    git.checkout("master");

    git.log();

    let options =
        &[
            GenerateGraphOption::new("head_behind_001_head_col", git::SortCommit::Chronological)
                .with_head_col(),
        ];

    copy_git_dir(repo_path, "head_behind_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// 同上，但領先 2 個 commit：中間那個 commit 一路延續同一條非 col-0 的
/// lane，直到 HEAD 那一列才收斂，不會提前落進 col 0。
#[test]
fn head_behind_002() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("ahead");
    git.commit("003", "2024-01-03");
    git.commit("004", "2024-01-04");

    git.checkout("master");

    git.log();

    let options =
        &[
            GenerateGraphOption::new("head_behind_002_head_col", git::SortCommit::Chronological)
                .with_head_col(),
        ];

    copy_git_dir(repo_path, "head_behind_002");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// 同上（領先 2 個），且工作區有變更：virtual row 的線接在 HEAD 欄（col 0），
/// col 0 在 HEAD 上方全空，所以這條線不會穿過領先分支的任何 commit 圓圈。
#[test]
fn head_behind_003() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("ahead");
    git.commit("003", "2024-01-03");
    git.commit("004", "2024-01-04");

    git.checkout("master");
    git.dirty();

    git.log();

    let options =
        &[
            GenerateGraphOption::new("head_behind_003_head_col", git::SortCommit::Chronological)
                .with_head_col()
                .with_cells(),
        ];

    copy_git_dir(repo_path, "head_behind_003");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// 長線截斷遇上 HEAD 保留欄與 virtual row：020 → 002（HEAD）的線被截斷，
/// 在等 HEAD 的 `↑` 開在 col 0；virtual row 從上面補下來的線跟 `↑` 同格
/// 時畫 `↑`。
#[test]
fn truncate_head_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("side");
    git.commit("010", "2024-01-03");
    git.commit("011", "2024-01-04");
    git.commit("012", "2024-01-05");
    git.commit("013", "2024-01-06");
    git.commit("014", "2024-01-07");

    git.checkout("master");
    git.checkout_b("ahead");
    git.commit("020", "2024-01-08");

    git.checkout("master");
    git.dirty();

    git.log();

    let options =
        &[
            GenerateGraphOption::new("truncate_head_001_head_col", git::SortCommit::Chronological)
                .with_head_col()
                .with_truncate(3)
                .with_cells(),
        ];

    copy_git_dir(repo_path, "truncate_head_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// stash 疊在 HEAD 上，且工作區另外還有未 commit 的變更：stash 的 first
/// parent 就是 HEAD，很容易被誤判成「HEAD 的後代」而放行到 col 0。virtual
/// row 的線要接在 HEAD 欄，不能穿過 stash 的圓圈。
#[test]
fn stash_head_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.stash("2024-01-03");
    git.dirty();

    git.log();

    let options =
        &[
            GenerateGraphOption::new("stash_head_001_head_col", git::SortCommit::Chronological)
                .with_head_col()
                .with_cells(),
        ];

    copy_git_dir(repo_path, "stash_head_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// 工作區有變更、HEAD 不在第一列：HEAD 欄從第 0 列到 HEAD 要有接到 virtual
/// row 的線。HEAD 上方有 merge，交會處的顏色與 junction 由 cells 快照釘住。
#[test]
fn virtual_row_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");

    git.checkout_b("20");
    git.commit("021", "2024-01-05");

    git.checkout("master");
    git.merge(&["20"], "2024-01-06");

    git.checkout("10");
    git.dirty();

    git.log();

    let options = &[
        GenerateGraphOption::new("virtual_row_001_chrono", git::SortCommit::Chronological)
            .with_head()
            .with_cells(),
        GenerateGraphOption::new("virtual_row_001_head_col", git::SortCommit::Chronological)
            .with_head_col()
            .with_cells(),
    ];

    copy_git_dir(repo_path, "virtual_row_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// graph 不依賴 working changes：同一個 repo 乾淨／有變更各算一次，每列的
/// edge 都一樣。以前 virtual row 的連線存在 graph 裡，fast path 沿用舊 graph
/// 時，`git restore` 之後線會留在畫面上。
#[test]
fn graph_ignores_working_changes() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");

    git.checkout("10");

    let row_edges = || -> Result<Vec<Vec<graph::Edge>>, Box<dyn std::error::Error>> {
        let repository = git::Repository::load(repo_path, git::SortCommit::Chronological, None)?;
        let head = ysgit::resolve_head_commit_hash(&repository);
        let graph = graph::calc_graph(
            &repository,
            head.as_ref(),
            true,
            graph::Truncation::new(100),
        );
        Ok((0..graph.row_count())
            .map(|row| graph.row_edges(row).to_vec())
            .collect())
    };

    let clean = row_edges()?;
    git.dirty();
    assert!(!git::load_working_changes(repo_path)?.is_empty());
    assert_eq!(row_edges()?, clean);

    Ok(())
}

/// filtered graph + 工作區有變更：HEAD 上方有被隱藏的 remote-only commit，
/// 所以 filtered graph 的 row 與 raw index 不同，anchor 要落在 filtered 的列上。
#[test]
fn virtual_row_filtered_001() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();

    let git = &GitRepository::new(repo_path);

    git.init();

    git.commit("001", "2024-01-01");
    git.commit("002", "2024-01-02");

    git.checkout_b("10");
    git.commit("011", "2024-01-03");

    git.checkout("master");
    git.commit("003", "2024-01-04");

    git.checkout_b("tmp");
    git.commit("021", "2024-01-05");
    git.update_remote_ref("20", "HEAD");

    git.checkout("master");
    git.branch_d("tmp");
    git.commit("004", "2024-01-06");

    git.checkout("10");
    git.dirty();

    git.log();

    let options =
        &[
            GenerateGraphOption::new("virtual_row_filtered_001", git::SortCommit::Chronological)
                .with_head_col()
                .with_filtered()
                .with_cells(),
        ];

    copy_git_dir(repo_path, "virtual_row_filtered_001");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream branch_011：兩兩一組的 branch 在 master 的中間 commit 之後相互接替。
#[test]
fn branch_011() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);
    let mut date = date(2024, 1, 1);
    let mut next_date = || {
        let result = date.to_string();
        date = date.checked_add(1.day()).unwrap();
        result
    };

    git.init();
    git.commit("Initial commit", &next_date());

    for branch in ["a", "b", "c", "d"] {
        git.checkout("master");
        git.checkout_b(branch);
        git.commit(&format!("Start {branch}"), &next_date());
    }

    for (merged, started) in [(["c", "d"], ["e", "f"]), (["a", "b"], ["g", "h"])] {
        git.checkout("master");
        for branch in merged {
            git.merge(&[branch], &next_date());
        }
        git.commit("Update main", &next_date());

        for branch in started {
            git.checkout("master");
            git.checkout_b(branch);
            git.commit(&format!("Start {branch}"), &next_date());
        }
    }

    git.checkout("master");
    for branch in ["e", "f", "g", "h"] {
        git.merge(&[branch], &next_date());
    }

    git.log();

    let options = &[
        GenerateGraphOption::new("branch_011_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("branch_011_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "branch_011");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream merge_013：為 a 預留 merge 線，會迫使 b 的繞道多佔一欄。
#[test]
fn merge_013() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.merge(&["a"], "2024-01-04");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-05");

    git.checkout("b");
    git.checkout_b("d");
    git.commit("Follow up on b", "2024-01-06");

    git.checkout("master");
    git.merge(&["b"], "2024-01-07");
    git.checkout_b("e");
    git.commit("Start e", "2024-01-08");

    git.checkout("master");
    git.merge(&["c"], "2024-01-09");
    git.merge(&["e"], "2024-01-10");
    git.merge(&["d"], "2024-01-11");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_013_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_013_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_013");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream merge_014：master 的同一個 commit 分別 merge 進 a 與 b，兩者可共用一條繞道。
#[test]
fn merge_014() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.commit("Update main 1", "2024-01-04");
    git.checkout("b");
    git.merge(&["master"], "2024-01-05");
    git.commit("Continue b", "2024-01-06");

    git.checkout("master");
    git.commit("Update main 2", "2024-01-07");
    git.checkout("b");
    git.merge(&["master"], "2024-01-08");
    git.checkout("a");
    git.merge(&["master"], "2024-01-09");

    git.checkout("master");
    git.commit("Update main 3", "2024-01-10");
    git.merge(&["b"], "2024-01-11");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-12");

    git.checkout("master");
    git.commit("Update main 4", "2024-01-13");
    git.checkout("c");
    git.merge(&["master"], "2024-01-14");

    git.checkout("master");
    git.merge(&["a"], "2024-01-15");
    git.merge(&["c"], "2024-01-16");

    git.log();

    let options = &[
        GenerateGraphOption::new("merge_014_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("merge_014_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "merge_014");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream complex_005：c 最短的繞道要涵蓋 a 與 b 所需的欄。
#[test]
fn complex_005() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);
    let mut date = date(2024, 1, 1);
    let mut next_date = || {
        let result = date.to_string();
        date = date.checked_add(1.day()).unwrap();
        result
    };

    git.init();
    git.commit("Initial commit", &next_date());

    for branch in ["a", "b", "c"] {
        git.checkout("master");
        git.checkout_b(branch);
        git.commit(&format!("Start {branch}"), &next_date());
    }

    git.checkout("master");
    git.merge(&["b"], &next_date());

    git.checkout("c");
    git.checkout_b("d");
    git.commit("Follow up on c", &next_date());

    git.checkout("master");
    git.merge(&["c"], &next_date());
    git.checkout_b("e");
    git.commit("Start e", &next_date());

    git.checkout("master");
    git.merge(&["a"], &next_date());

    for branch in ["d", "e"] {
        git.checkout(branch);
        git.commit(&format!("Continue {branch}"), &next_date());
    }

    for branch in ["f", "g"] {
        git.checkout("master");
        git.checkout_b(branch);
        git.commit(&format!("Start {branch}"), &next_date());
    }

    git.checkout("master");
    for branch in ["f", "g", "e", "d"] {
        git.merge(&[branch], &next_date());
    }

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_005_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_005_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "complex_005");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream complex_006：重用 f 的欄給 a，會迫使 c 的 merge 繞過 d 並多開一欄。
#[test]
fn complex_006() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.merge(&["b"], "2024-01-04");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-05");
    git.checkout_b("d");
    git.commit("Follow up on c", "2024-01-06");

    git.checkout("master");
    git.merge(&["a"], "2024-01-07");
    git.checkout_b("e");
    git.commit("Start e", "2024-01-08");

    git.checkout("master");
    git.merge(&["c"], "2024-01-09");
    git.checkout_b("f");
    git.commit("Start f", "2024-01-10");

    git.checkout("master");
    git.merge(&["d"], "2024-01-11");
    git.merge(&["f"], "2024-01-12");
    git.merge(&["e"], "2024-01-13");

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_006_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_006_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "complex_006");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream complex_008：若先走最舊的 merge，會迫使 c 的繞道多佔一欄。
#[test]
fn complex_008() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");
    git.checkout_b("b");
    git.commit("Follow up on a", "2024-01-03");

    git.checkout("master");
    git.merge(&["a"], "2024-01-04");
    git.checkout("b");
    git.checkout_b("c");
    git.commit("Follow up on b", "2024-01-05");

    git.checkout("master");
    git.merge(&["b"], "2024-01-06");
    git.checkout_b("d");
    git.commit("Start d", "2024-01-07");

    git.checkout("c");
    git.checkout_b("e");
    git.commit("Follow up on c", "2024-01-08");

    git.checkout("master");
    git.merge(&["c"], "2024-01-09");
    git.merge(&["d"], "2024-01-10");
    git.merge(&["e"], "2024-01-11");

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_008_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_008_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "complex_008");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream complex_010：永遠選最後一個空出來的欄，會讓 a 的繞道變寬。
#[test]
fn complex_010() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("a");
    git.checkout_b("c");
    git.commit("Follow up on a", "2024-01-04");

    git.checkout("master");
    git.merge(&["b"], "2024-01-05");

    git.checkout("c");
    git.commit("Continue c", "2024-01-06");

    git.checkout("master");
    git.merge(&["a"], "2024-01-07");

    git.checkout("c");
    git.checkout_b("d");
    git.commit("Follow up on c", "2024-01-08");

    git.checkout("master");
    git.checkout_b("e");
    git.commit("Start e", "2024-01-09");

    git.checkout("master");
    git.merge(&["c"], "2024-01-10");

    git.checkout_b("f");
    git.commit("Start f", "2024-01-11");

    git.checkout("master");
    git.merge(&["f"], "2024-01-12");
    git.merge(&["d"], "2024-01-13");
    git.merge(&["e"], "2024-01-14");

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_010_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_010_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "complex_010");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream complex_011：先走最長的繞道，可讓 b 與 e 共用一欄。
#[test]
fn complex_011() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-04");

    git.checkout("master");
    git.commit("Update main 1", "2024-01-05");

    git.checkout("b");
    git.merge(&["master"], "2024-01-06");

    git.checkout("master");
    git.checkout_b("d");
    git.commit("Start d", "2024-01-07");

    git.checkout("master");
    git.merge(&["d"], "2024-01-08");

    git.checkout("a");
    git.merge(&["master"], "2024-01-09");

    git.checkout("master");
    git.merge(&["c"], "2024-01-10");
    git.merge(&["b"], "2024-01-11");

    git.checkout_b("e");
    git.commit("Start e", "2024-01-12");

    git.checkout("a");
    git.merge(&["master"], "2024-01-13");

    git.checkout("master");
    git.commit("Update main 2", "2024-01-14");

    git.checkout("a");
    git.merge(&["master"], "2024-01-15");

    git.checkout("master");
    git.commit("Update main 3", "2024-01-16");

    git.checkout("e");
    git.merge(&["master"], "2024-01-17");

    git.checkout("master");
    git.merge(&["a"], "2024-01-18");

    git.checkout_b("f");
    git.commit("Start f", "2024-01-19");

    git.checkout("master");
    git.checkout_b("g");
    git.commit("Start g", "2024-01-20");

    git.checkout("master");
    git.merge(&["e"], "2024-01-21");
    git.merge(&["g"], "2024-01-22");
    git.merge(&["f"], "2024-01-23");

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_011_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_011_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "complex_011");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

/// upstream complex_012：五條同步線不論正向或反向的 parent 順序，都需要多一欄。
#[test]
fn complex_012() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.merge(&["a"], "2024-01-04");

    git.checkout_b("c");
    git.commit("Start c", "2024-01-05");

    git.checkout("master");
    git.checkout_b("d");
    git.commit("Start d", "2024-01-06");

    git.checkout("b");
    git.merge(&["master"], "2024-01-07");

    git.checkout("master");
    git.checkout_b("e");
    git.commit("Start e", "2024-01-08");

    git.checkout("master");
    git.merge(&["d"], "2024-01-09");

    git.checkout("c");
    git.merge(&["master"], "2024-01-10");

    git.checkout("master");
    git.merge(&["e"], "2024-01-11");

    git.checkout_b("f");
    git.commit("Start f", "2024-01-12");

    git.checkout("b");
    git.merge(&["master"], "2024-01-13");

    git.checkout("master");
    git.merge(&["c"], "2024-01-14");

    git.checkout_b("g");
    git.commit("Start g", "2024-01-15");

    git.checkout("master");
    git.merge(&["f"], "2024-01-16");

    git.checkout("g");
    git.merge(&["master"], "2024-01-17");

    git.checkout("master");
    git.checkout_b("h");
    git.commit("Start h", "2024-01-18");

    git.checkout("master");
    git.merge(&["b"], "2024-01-19");

    git.checkout("h");
    git.merge(&["master"], "2024-01-20");

    git.checkout("master");
    git.checkout_b("i");
    git.commit("Start i", "2024-01-21");

    git.checkout("master");
    git.checkout_b("j");
    git.commit("Start j", "2024-01-22");

    git.checkout("master");
    git.merge(&["j"], "2024-01-23");
    git.merge(&["i"], "2024-01-24");
    git.merge(&["h"], "2024-01-25");
    git.merge(&["g"], "2024-01-26");

    git.log();

    let options = &[
        GenerateGraphOption::new("complex_012_chrono", git::SortCommit::Chronological),
        GenerateGraphOption::new("complex_012_topo", git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, "complex_012");

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn branch_010_open() -> TestResult {
    branch_010(
        ["branch_010_open_chrono", "branch_010_open_topo"],
        None,
        false,
    )
}

#[test]
fn branch_010_merged() -> TestResult {
    branch_010(
        ["branch_010_merged_chrono", "branch_010_merged_topo"],
        Some("branch_010_merged_chrono_max_count_7"),
        true,
    )
}

/// upstream branch_010：同一時間只有兩條 branch 重疊：a 與 d 可共用一欄，b 與 c 也可共用一欄。
///
/// `max_count_name` 給定時另外輸出 `max_count(7)` 的版本：a 的 merge 可見，
/// 但它的第二個 parent 落在載入範圍之外。
fn branch_010(
    names: [&'static str; 2],
    max_count_name: Option<&'static str>,
    merge_d: bool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.merge(&["b"], "2024-01-04");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-05");

    git.checkout("master");
    git.merge(&["a"], "2024-01-06");
    git.checkout_b("d");
    git.commit("Start d", "2024-01-07");

    git.checkout("master");
    git.merge(&["c"], "2024-01-08");
    if merge_d {
        git.merge(&["d"], "2024-01-09");
    }

    git.log();

    let [chrono, topo] = names;
    let mut options = vec![
        GenerateGraphOption::new(chrono, git::SortCommit::Chronological),
        GenerateGraphOption::new(topo, git::SortCommit::Topological),
    ];
    if let Some(name) = max_count_name {
        options
            .push(GenerateGraphOption::new(name, git::SortCommit::Chronological).with_max_count(7));
    }

    copy_git_dir(repo_path, chrono.trim_end_matches("_chrono"));

    generate_and_output_text_graphs(repo_path, &options);
    assert_text_graphs(&options);

    Ok(())
}

#[test]
fn merge_012_open() -> TestResult {
    merge_012(["merge_012_open_chrono", "merge_012_open_topo"], false)
}

#[test]
fn merge_012_merged() -> TestResult {
    merge_012(["merge_012_merged_chrono", "merge_012_merged_topo"], true)
}

/// upstream merge_012：branch d 從 b 的 tip 長出來，b 的 merge 繞道可能先擠掉 c 再擠掉 a。
fn merge_012(names: [&'static str; 2], merge_followup: bool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-04");

    git.checkout("master");
    git.merge(&["a"], "2024-01-05");

    git.checkout("b");
    git.commit("Continue b", "2024-01-06");
    git.checkout_b("d");
    git.commit("Follow up on b", "2024-01-07");

    git.checkout("master");
    git.merge(&["c"], "2024-01-08");
    git.merge(&["b"], "2024-01-09");
    if merge_followup {
        git.merge(&["d"], "2024-01-10");
    }

    git.log();

    let [chrono, topo] = names;
    let options = &[
        GenerateGraphOption::new(chrono, git::SortCommit::Chronological),
        GenerateGraphOption::new(topo, git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, chrono.trim_end_matches("_chrono"));

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_015_direct() -> TestResult {
    merge_015("merge_015_direct_topo", false)
}

#[test]
fn merge_015_detour() -> TestResult {
    merge_015("merge_015_detour_topo", true)
}

/// upstream merge_015：branch a 與 c 同步同一個 commit：除非 d、e 插進來，否則只有 c 需要繞道。
fn merge_015(name: &'static str, extra_branches: bool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");
    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");
    git.checkout("master");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-04");

    git.checkout("master");
    git.merge(&["b"], "2024-01-05");
    git.checkout("c");
    git.merge(&["master"], "2024-01-06");

    if extra_branches {
        git.checkout("master");
        git.checkout_b("d");
        git.commit("Start d", "2024-01-07");
    }

    git.checkout("a");
    git.merge(&["master"], "2024-01-08");

    git.checkout("master");
    if extra_branches {
        git.checkout_b("e");
        git.commit("Start e", "2024-01-09");
        git.checkout("master");
        git.merge(&["e"], "2024-01-10");
    }
    git.merge(&["a"], "2024-01-11");
    if extra_branches {
        git.merge(&["d"], "2024-01-12");
    }
    git.merge(&["c"], "2024-01-13");

    git.log();

    let options = &[GenerateGraphOption::new(name, git::SortCommit::Topological)];

    copy_git_dir(repo_path, name);

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn merge_016_short() -> TestResult {
    merge_016("merge_016_short_topo", false)
}

#[test]
fn merge_016_wide() -> TestResult {
    merge_016("merge_016_wide_topo", true)
}

/// upstream merge_016：即使 b 與 a 之間還有其他 merge，同步進 c 的線仍可使用 b 的欄。
fn merge_016(name: &'static str, extra_branches: bool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");
    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");
    git.checkout("master");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-04");

    if extra_branches {
        for (branch, date) in [
            ("g", "2024-01-05"),
            ("h", "2024-01-06"),
            ("i", "2024-01-07"),
        ] {
            git.checkout("master");
            git.checkout_b(branch);
            git.commit(&format!("Start {branch}"), date);
        }
    }

    git.checkout("master");
    git.merge(&["b"], "2024-01-08");
    git.checkout("c");
    git.merge(&["master"], "2024-01-09");

    git.checkout("master");
    if extra_branches {
        git.merge(&["g"], "2024-01-10");
        git.merge(&["h"], "2024-01-11");
        git.merge(&["i"], "2024-01-12");
    }
    git.merge(&["a"], "2024-01-13");
    git.checkout_b("d");
    git.commit("Start d", "2024-01-14");

    git.checkout("master");
    git.merge(&["c"], "2024-01-15");
    git.checkout_b("e");
    git.commit("Start e", "2024-01-16");
    git.checkout("master");
    git.checkout_b("f");
    git.commit("Start f", "2024-01-17");

    git.checkout("master");
    git.merge(&["d"], "2024-01-18");
    git.merge(&["e"], "2024-01-19");
    git.merge(&["f"], "2024-01-20");

    git.log();

    let options = &[GenerateGraphOption::new(name, git::SortCommit::Topological)];

    copy_git_dir(repo_path, name);

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn complex_007_standalone() -> TestResult {
    complex_007(["complex_007_chrono", "complex_007_topo"], false)
}

#[test]
fn complex_007_wider() -> TestResult {
    complex_007(["complex_007_wider_chrono", "complex_007_wider_topo"], true)
}

/// upstream complex_007：交錯的 master 同步進 a 與 d，留下兩條互不相交的繞道。
fn complex_007(names: [&'static str; 2], extra_branches: bool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("b");
    git.commit("Start b", "2024-01-02");
    git.checkout("master");
    git.checkout_b("a");
    git.commit("Start a", "2024-01-03");

    git.checkout("master");
    git.merge(&["b"], "2024-01-04");
    git.checkout("a");
    git.merge(&["master"], "2024-01-05");

    git.checkout("master");
    git.commit("Update main", "2024-01-06");
    git.checkout_b("c");
    git.commit("Start c", "2024-01-07");
    git.checkout("master");
    git.checkout_b("d");
    git.commit("Start d", "2024-01-08");

    git.checkout("master");
    git.merge(&["c"], "2024-01-09");
    git.checkout("d");
    git.merge(&["master"], "2024-01-10");

    git.checkout("master");
    git.merge(&["a"], "2024-01-11");
    git.checkout_b("e");
    git.commit("Start e", "2024-01-12");
    git.checkout("d");
    git.merge(&["master"], "2024-01-13");

    git.checkout("master");
    git.merge(&["e"], "2024-01-14");
    git.merge(&["d"], "2024-01-15");

    if extra_branches {
        // A wider group of unrelated branches should leave the earlier detours unchanged.
        git.commit("Update main", "2024-01-16");
        let mut date = date(2024, 1, 17);
        let mut next_date = || {
            let result = date.to_string();
            date = date.checked_add(1.day()).unwrap();
            result
        };
        let branches = ["f", "g", "h", "i", "j"];
        for branch in branches {
            git.checkout("master");
            git.checkout_b(branch);
            git.commit(&format!("Start {branch}"), &next_date());
        }
        git.checkout("master");
        for branch in branches {
            git.merge(&[branch], &next_date());
        }
    }

    git.log();

    let [chrono, topo] = names;
    let options = &[
        GenerateGraphOption::new(chrono, git::SortCommit::Chronological),
        GenerateGraphOption::new(topo, git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, chrono.trim_end_matches("_chrono"));

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

#[test]
fn complex_009_open() -> TestResult {
    complex_009(["complex_009_open_chrono", "complex_009_open_topo"], false)
}

#[test]
fn complex_009_merged() -> TestResult {
    complex_009(
        ["complex_009_merged_chrono", "complex_009_merged_topo"],
        true,
    )
}

/// upstream complex_009：branch a 與 d 可共用一欄，把 e 的欄留給 b 的繞道。
fn complex_009(names: [&'static str; 2], merge_e: bool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo_path = dir.path();
    let git = &GitRepository::new(repo_path);

    git.init();
    git.commit("Initial commit", "2024-01-01");

    git.checkout_b("a");
    git.commit("Start a", "2024-01-02");

    git.checkout("master");
    git.checkout_b("b");
    git.commit("Start b", "2024-01-03");

    git.checkout("master");
    git.merge(&["a"], "2024-01-04");
    git.commit("Update main", "2024-01-05");

    git.checkout("b");
    git.checkout_b("c");
    git.commit("Follow up on b", "2024-01-06");

    git.checkout("master");
    git.checkout_b("d");
    git.commit("Start d", "2024-01-07");

    git.checkout("master");
    git.merge(&["b"], "2024-01-08");

    git.checkout_b("e");
    git.commit("Start e", "2024-01-09");

    git.checkout("master");
    git.merge(&["c"], "2024-01-10");
    git.merge(&["d"], "2024-01-11");
    if merge_e {
        git.merge(&["e"], "2024-01-12");
    }

    git.log();

    let [chrono, topo] = names;
    let options = &[
        GenerateGraphOption::new(chrono, git::SortCommit::Chronological),
        GenerateGraphOption::new(topo, git::SortCommit::Topological),
    ];

    copy_git_dir(repo_path, chrono.trim_end_matches("_chrono"));

    generate_and_output_text_graphs(repo_path, options);
    assert_text_graphs(options);

    Ok(())
}

struct GitRepository<'a> {
    path: &'a Path,
}

impl GitRepository<'_> {
    fn new(path: &'_ Path) -> GitRepository<'_> {
        GitRepository { path }
    }

    fn init(&self) {
        self.run(&["init", "-b", "master"], "");
    }

    fn commit(&self, message: &str, date: &str) {
        let datetime_str = parse_date(date).to_string();
        self.run(&["commit", "--allow-empty", "-m", message], &datetime_str);
    }

    fn checkout(&self, branch_name: &str) {
        self.run(&["checkout", branch_name], "");
    }

    fn checkout_b(&self, branch_name: &str) {
        self.run(&["checkout", "-b", branch_name], "");
    }

    fn checkout_orphan(&self, branch_name: &str) {
        self.run(&["checkout", "--orphan", branch_name], "");
    }

    fn merge(&self, branch_names: &[&str], date: &str) {
        let datetime_str = parse_date(date).to_string();
        let mut args = vec!["merge", "--no-ff", "--no-log"];
        args.extend_from_slice(branch_names);
        self.run(&args, &datetime_str);
    }

    fn branch_d(&self, branch_name: &str) {
        self.run(&["branch", "-D", branch_name], "");
    }

    fn stash(&self, date: &str) {
        let dummy_file_path = self.path.join("stash.txt");
        std::fs::File::create(dummy_file_path).unwrap();

        let datetime_str = parse_date(date).to_string();
        self.run(&["stash", "--include-untracked"], &datetime_str);
    }

    /// 建 `refs/remotes/origin/<name>` 指向 `rev`，模擬只有 remote 看得到的 commit。
    fn update_remote_ref(&self, name: &str, rev: &str) {
        let refname = format!("refs/remotes/origin/{name}");
        self.run(&["update-ref", &refname, rev], "");
    }

    /// 留一個未追蹤的檔案，讓工作區有變更（virtual row 會出現）。
    fn dirty(&self) {
        std::fs::write(self.path.join("dirty.txt"), "dirty").unwrap();
    }

    fn rev_parse_head(&self) -> String {
        let output = self.run(&["rev-parse", "HEAD"], "");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    fn log(&self) {
        let output = self.run(&["log", "--pretty=format:%h %s", "--graph", "--all"], "");
        println!("{}", String::from_utf8(output.stdout).unwrap())
    }

    fn run(&self, args: &[&str], datetime_str: &str) -> std::process::Output {
        let out = Command::new("git")
            .args(args)
            .current_dir(self.path)
            .env("GIT_AUTHOR_NAME", "Author Name")
            .env("GIT_AUTHOR_EMAIL", "author@example.com")
            .env("GIT_AUTHOR_DATE", datetime_str)
            .env("GIT_COMMITTER_NAME", "Committer Name")
            .env("GIT_COMMITTER_EMAIL", "committer@example.com")
            .env("GIT_COMMITTER_DATE", datetime_str)
            .env("GIT_CONFIG_NOSYSTEM", "true")
            .env("HOME", "/dev/null")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("GIT_CONFIG_GLOBAL")
            .output()
            .unwrap_or_else(|_| panic!("failed to execute git {}", args.join(" ")));
        println!("git {}: returned {}", args.join(" "), out.status,);
        out
    }
}

fn parse_date(date: &str) -> Timestamp {
    TimeZone::UTC
        .to_timestamp(date.parse::<Date>().unwrap().at(1, 2, 3, 0))
        .unwrap()
}

struct GenerateGraphOption {
    output_name: &'static str,
    sort: git::SortCommit,
    max_count: Option<usize>,
    // 是否要把 repo 實際的 HEAD 傳給 `calc_graph`。為 false 時（預設值，
    // 早期的案例都用這個），HEAD 會被視為未知（`None`）——這跟 PNG 時代的
    // snapshot 產生方式完全一致，當年一律無條件呼叫
    // `calc_graph(&repository, None, false)`。
    pass_head: bool,
    // 是否為 HEAD 保留一欄（`reserve_head_col`），隱含 `pass_head`。
    reserve_head_col: bool,
    // 輸出隱藏 remote-only commit 之後的 filtered graph，而不是完整的 graph。
    filtered: bool,
    // 另外輸出帶顏色的 `<name>.cells.txt`。glyph golden 不比顏色，這份補上。
    cells: bool,
    // 長線截斷。預設跟 app 一樣（K=100、門檻 64）；既有 case 都遠低於門檻，
    // 所以畫面完全不變，這本身就是「一般 repo 不受影響」的驗收。
    trunc: graph::Truncation,
    // 欄寬上限：`Some(n)` 時只畫 n 欄（最後一欄是溢位欄）。
    max_cols: Option<usize>,
}

impl GenerateGraphOption {
    fn new(output_name: &'static str, sort: git::SortCommit) -> GenerateGraphOption {
        GenerateGraphOption {
            output_name,
            sort,
            max_count: None,
            pass_head: false,
            reserve_head_col: false,
            filtered: false,
            cells: false,
            trunc: graph::Truncation::new(100),
            max_cols: None,
        }
    }

    /// 用小 K 強制截斷，不管圖寬門檻。
    fn with_truncate(mut self, max_edge_rows: usize) -> GenerateGraphOption {
        self.trunc = graph::Truncation {
            max_edge_rows,
            min_graph_width: 0,
        };
        self
    }

    fn with_max_cols(mut self, max_cols: usize) -> GenerateGraphOption {
        self.max_cols = Some(max_cols);
        self
    }

    fn with_max_count(mut self, max_count: usize) -> GenerateGraphOption {
        self.max_count = Some(max_count);
        self
    }

    fn with_head(mut self) -> GenerateGraphOption {
        self.pass_head = true;
        self
    }

    fn with_head_col(mut self) -> GenerateGraphOption {
        self.pass_head = true;
        self.reserve_head_col = true;
        self
    }

    fn with_filtered(mut self) -> GenerateGraphOption {
        self.filtered = true;
        self
    }

    fn with_cells(mut self) -> GenerateGraphOption {
        self.cells = true;
        self
    }

    fn cells_golden(&self) -> String {
        format!("{SNAPSHOT_DIR}/{}.cells.txt", self.output_name)
    }

    fn cells_actual(&self) -> String {
        format!("{OUTPUT_DIR}/{}.cells.txt", self.output_name)
    }

    fn edges_golden(&self) -> String {
        format!("{SNAPSHOT_DIR}/{}.edges.txt", self.output_name)
    }

    fn edges_actual(&self) -> String {
        format!("{OUTPUT_DIR}/{}.edges.txt", self.output_name)
    }

    /// 這個案例擁有的每一份 snapshot：每種欄寬各一份。
    fn keys(&self) -> impl Iterator<Item = SnapshotKey> {
        let name = self.output_name;
        WIDTHS
            .into_iter()
            .map(move |width| SnapshotKey { name, width })
    }
}

/// 單一案例的 graph，只建構一次（一次 `git::Repository::load` +
/// `calc_graph`），再拿去對兩種欄寬與三種風格分別渲染。若為了換字元就
/// 依 width/style 各自重建一次，會讓整個測試套件的 git 子行程數量成倍
/// 增加，卻毫無好處——graph 的拓撲結構完全不依賴 width 或 style，只有
/// `build_text_cells` 的折疊（width）與 `GlyphSet::resolve`（style）才會
/// 受影響。
struct GraphSnapshotSource {
    subjects: Vec<String>,
    double_rows: Vec<Vec<graph::TextCell>>,
    single_rows: Vec<Vec<graph::TextCell>>,
    /// 保留下來是為了讓跨欄寬的不變性檢查能夠逐欄判斷 `Double` 當初是
    /// 否被允許合併它。若從渲染後的 cell 反推，只會是把實作邏輯重講
    /// 一遍而已。也是 `render_edges` 的資料來源：這是引擎的原始契約
    /// （含排序），比渲染後的字元更早釘住 regression。
    edges: Vec<Vec<graph::Edge>>,
    /// 每列 commit 自己的欄，`render_edges` 用來標出每列的錨點。
    cols: Vec<usize>,
    colors: Vec<ratatui::style::Color>,
}

impl GraphSnapshotSource {
    fn rows(&self, width: graph::CellWidthType) -> &[Vec<graph::TextCell>] {
        match width {
            graph::CellWidthType::Double => &self.double_rows,
            graph::CellWidthType::Single => &self.single_rows,
        }
    }
}

fn build_graph_snapshot_source(
    repo_path: &Path,
    option: &GenerateGraphOption,
) -> GraphSnapshotSource {
    let repository = git::Repository::load(repo_path, option.sort, option.max_count).unwrap();

    let head_hint: Option<git::CommitHash> = if option.pass_head {
        let hash = GitRepository::new(repo_path).rev_parse_head();
        Some(git::CommitHash::from(hash.as_str()))
    } else {
        None
    };

    let full = graph::calc_graph(
        &repository,
        head_hint.as_ref(),
        option.reserve_head_col,
        option.trunc,
    );
    let graph = if option.filtered {
        let remote_only = ysgit::find_remote_only_commits(&repository);
        Rc::new(
            ysgit::compute_filtered_graph_from(&repository, &remote_only, None, option.trunc)
                .expect("filtered case must have remote-only commits"),
        )
    } else {
        Rc::new(full)
    };
    // 工作區有變更時 virtual row 會顯示，HEAD 欄要補線接上去（跟 app 走同一條路）。
    let virtual_head_row = if git::load_working_changes(repo_path).unwrap().is_empty() {
        None
    } else {
        ysgit::resolve_head_commit_hash(&repository)
            .and_then(|h| repository.index_of(&h))
            .and_then(|raw| graph.row_of(raw))
    };

    let graph_colors = color::GraphColors::default();
    let graph_color_set = color::GraphColorSet::new(&graph_colors);
    let colors = graph_color_set
        .colors
        .iter()
        .map(|c| c.to_ratatui_color())
        .collect::<Vec<_>>();

    let cols = option
        .max_cols
        .map_or(graph.cell_count(), |m| m.min(graph.cell_count()));
    let double_rows = graph::build_text_graph(
        &graph,
        virtual_head_row,
        &colors,
        graph::CellWidthType::Double,
        cols,
    );
    let single_rows = graph::build_text_graph(
        &graph,
        virtual_head_row,
        &colors,
        graph::CellWidthType::Single,
        cols,
    );
    let subjects = (0..graph.row_count())
        .map(|row| repository.all_commits()[graph.raw_of(row)].subject.clone())
        .collect();
    let edges = (0..graph.row_count())
        .map(|row| graph.row_edges(row).to_vec())
        .collect();
    let cols = (0..graph.row_count()).map(|row| graph.col(row)).collect();

    GraphSnapshotSource {
        subjects,
        double_rows,
        single_rows,
        edges,
        cols,
        colors,
    }
}

/// 完全比照文字模式 graph 欄位的畫法渲染，透過 `graph::build_text_graph`
/// 與 `GlyphSet::resolve`，每個 commit 一行：`<graph glyphs>  <subject>`。
/// 不含 hash/date——原因見 #16 plan。
fn render_text_graph_styled(
    source: &GraphSnapshotSource,
    glyphs: graph::GlyphSet,
    width: graph::CellWidthType,
) -> String {
    let mut out = String::new();
    for (subject, cells) in source.subjects.iter().zip(source.rows(width)) {
        let graph_str: String = cells.iter().map(|c| glyphs.resolve(c.glyph)).collect();
        out.push_str(graph_str.trim_end());
        out.push_str("  ");
        out.push_str(subject);
        out.push('\n');
    }
    out
}

/// 帶顏色的快照：每格寫 rounded glyph 加調色盤 index（不在調色盤裡的顏色，
/// 例如 `Reset`，寫 `-`），兩種欄寬各一段。glyph golden 只比字元，顏色的
/// 回歸由這份抓。
fn render_cells(source: &GraphSnapshotSource) -> String {
    let mut out = String::new();
    for width in WIDTHS {
        out.push_str(match width {
            graph::CellWidthType::Double => "# double\n",
            graph::CellWidthType::Single => "# single\n",
        });
        for (subject, cells) in source.subjects.iter().zip(source.rows(width)) {
            let row: Vec<String> = cells
                .iter()
                .map(|c| {
                    let glyph = graph::GlyphSet::ROUNDED.resolve(c.glyph);
                    match source.colors.iter().position(|&x| x == c.color) {
                        Some(i) => format!("{glyph}{i}"),
                        None => format!("{glyph}-"),
                    }
                })
                .collect();
            out.push_str(&row.join(" "));
            out.push_str("  ");
            out.push_str(subject);
            out.push('\n');
        }
    }
    out
}

/// 每一列的原始 edge 契約（排序、去重之後）：commit 自己的欄，加上每條 edge
/// 的 `type@pos_x/associated_line_pos_x`，就是 `text.rs` 拿去畫圖的完整輸入。
/// glyph golden 只看得到渲染後的結果；lane 引擎換掉 merge 繞道時，欄位、
/// edge 順序、`associated_line_pos_x`（決定顏色）都可能在渲染結果不變的情況
/// 下悄悄改變，所以另外存一份原始資料當 regression 防線。
fn render_edges(source: &GraphSnapshotSource) -> String {
    let mut out = String::new();
    for (row, (&col, edges)) in source.cols.iter().zip(&source.edges).enumerate() {
        out.push_str(&format!("{row} col={col}"));
        for e in edges {
            out.push_str(&format!(
                " {:?}@{}/{}",
                e.edge_type, e.pos_x, e.associated_line_pos_x
            ));
        }
        out.push('\n');
    }
    out
}

/// 一條邊失去它的半格後，是否會不留痕跡地消失。
/// 這裡刻意寫死列舉，而不是從 `graph` 推導出來，這樣 `halves` 裡的
/// 錯誤項目跟這裡的錯誤項目才不會互相抵消——跟 `ANGULAR_SUBST` 與
/// `halves_match_the_original_edge_type_table` 的道理一樣。
fn leaves_no_trace(edge_type: graph::EdgeType) -> bool {
    match edge_type {
        graph::EdgeType::Vertical
        | graph::EdgeType::Up
        | graph::EdgeType::Down
        | graph::EdgeType::Left
        | graph::EdgeType::RightTop
        | graph::EdgeType::RightBottom
        // 箭頭只佔 symbol 半格、不往右延伸。
        | graph::EdgeType::TruncDown
        | graph::EdgeType::TruncUp => true,
        graph::EdgeType::Horizontal
        | graph::EdgeType::Right
        | graph::EdgeType::LeftTop
        | graph::EdgeType::LeftBottom => false,
    }
}

fn is_junction(glyph: graph::Glyph) -> bool {
    matches!(
        glyph,
        graph::Glyph::TeeDown
            | graph::Glyph::TeeUp
            | graph::Glyph::TeeRight
            | graph::Glyph::TeeLeft
            | graph::Glyph::Cross
    )
}

/// 獨立於 renderer 之外，從原始的 edges 重新算出 `Column::can_merge`
/// 的兩個判斷依據。刻意保持兩個各自獨立的值，不縮減成單一 bool，
/// 是因為下面不變性檢查裡顏色的那一半，只在第一個依據成立時才站得
/// 住腳。
///
/// 少於兩條邊的欄位沒有東西可以互相牴觸，所以一律算作 uniform——
/// 合併它反正是個 no-op，判定為 true 只是讓它走一趟相等性檢查，
/// 而不是直接跳過。
fn column_merge_reasons(source: &GraphSnapshotSource, row: usize, col: usize) -> (bool, usize) {
    let in_col: Vec<_> = source.edges[row]
        .iter()
        .filter(|e| e.pos_x == col)
        .collect();
    let color_of = |e: &graph::Edge| source.colors[e.associated_line_pos_x % source.colors.len()];
    let uniform = in_col.windows(2).all(|w| color_of(w[0]) == color_of(w[1]));
    let traceless = in_col
        .iter()
        .filter(|e| leaves_no_trace(e.edge_type))
        .count();
    (uniform, traceless)
}

/// 兩種欄寬之間必須成立的關係，每個案例都會檢查。
///
/// 1. **只要 `Double` 合併了，`Single` 就要畫出一樣的 glyph。** 唯一
///    的例外是方向只往右的欄位：`Double` 會把 symbol 留空、把 `─`
///    畫在 connector 裡，而 `Single` 只有一格可以畫。
/// 2. **只要沒合併，`Double` 就完全不畫任何交會符號**——那一格只會
///    是單一條邊自己的 glyph，絕不會是組合出來的。
///
/// 顏色只在整欄都是同一個顏色時才比較。`Double` 的顏色是從贏者全拿
/// 的那一輪（`place`，同分時後寫入者勝出）取得，`Single` 則是從
/// `Column::symbol_color`（先寫入者勝出）取得，所以在 *traceless*
/// 規則下合併的欄位，兩邊顏色是可能合理地不一致的：兩條同等級但
/// 顏色不同的邊，會依相反的方向決出勝負。只有整欄都是同一顏色時，
/// 這兩種決勝規則之間才沒有分歧的空間。
///
/// 這兩條規則合在一起，把合併規則從雙向都釘死了：symbol 那半格出現
/// 交會符號，代表這一欄本來就可合併；一欄可合併，也代表 symbol 那半
/// 格會跟 `Single` 一致。不管是把規則反過來寫、乾脆拿掉，還是放寬成
/// 「只要有邊就合併」，在這裡都會測試失敗。（這裡取代掉的舊超集關係
/// 就辦不到這點：就算把合併那段邏輯整段刪掉，那條舊關係一樣會通過。）
///
/// 這裡比較的是 `TextCell`，不是渲染後的字元，所以完全不涉及
/// `GlyphSet`。一個聯集最終會解析成哪個交會字元，是由 `graph/text.rs`
/// 的單元測試釘住的，那些測試窮舉了全部 16 種方向組合。
fn assert_cross_width_invariants(option: &GenerateGraphOption, source: &GraphSnapshotSource) {
    let name = option.output_name;
    for (row, (double_row, single_row)) in source
        .double_rows
        .iter()
        .zip(&source.single_rows)
        .enumerate()
    {
        assert_eq!(
            double_row.len(),
            single_row.len() * 2,
            "{name}: row {row} single width isn't half of double width"
        );

        for (col, single_cell) in single_row.iter().enumerate() {
            let symbol = double_row[2 * col];
            let connector = double_row[2 * col + 1];

            let (uniform, traceless) = column_merge_reasons(source, row, col);
            if !(uniform || traceless >= 2) {
                assert!(
                    !is_junction(symbol.glyph),
                    "{name}: row {row} col {col} merged a column it shouldn't have ({:?})",
                    symbol.glyph
                );
                continue;
            }

            let lone_right_stub =
                symbol.glyph == graph::Glyph::Blank && connector.glyph != graph::Glyph::Blank;
            let expected = if lone_right_stub {
                (graph::Glyph::Horiz, connector.color)
            } else {
                (symbol.glyph, symbol.color)
            };
            assert_eq!(
                single_cell.glyph, expected.0,
                "{name}: row {row} col {col} merged column doesn't match single width"
            );
            if uniform {
                assert_eq!(
                    single_cell.color, expected.1,
                    "{name}: row {row} col {col} single-coloured column disagrees on colour"
                );
            }
        }
    }
}

/// 用來辨識單一份 snapshot：某個案例在某種欄寬下的渲染結果。每個案例
/// 兩種欄寬都會檢查，所以欄寬是 snapshot 身分的一部分，而不是案例
/// 本身的屬性。
#[derive(Clone, Copy)]
struct SnapshotKey {
    name: &'static str,
    width: graph::CellWidthType,
}

impl SnapshotKey {
    /// 每種欄寬的檔名後綴都只在這裡寫一次。
    fn width_suffix(self) -> &'static str {
        match self.width {
            graph::CellWidthType::Double => "",
            graph::CellWidthType::Single => "_single",
        }
    }

    fn golden(self) -> String {
        format!("{SNAPSHOT_DIR}/{}{}.txt", self.name, self.width_suffix())
    }

    fn actual(self, style_suffix: &str) -> String {
        format!(
            "{OUTPUT_DIR}/{}{}{style_suffix}.txt",
            self.name,
            self.width_suffix()
        )
    }
}

const WIDTHS: [graph::CellWidthType; 2] =
    [graph::CellWidthType::Double, graph::CellWidthType::Single];

const STYLES: [(&str, graph::GlyphSet); 3] = [
    ("", graph::GlyphSet::ROUNDED),
    ("_angular", graph::GlyphSet::ANGULAR),
    ("_ascii", graph::GlyphSet::ASCII),
];

fn generate_and_output_text_graphs(repo_path: &Path, options: &[GenerateGraphOption]) {
    create_output_dirs(OUTPUT_DIR);
    for option in options {
        let source = build_graph_snapshot_source(repo_path, option);
        assert_cross_width_invariants(option, &source);
        for key in option.keys() {
            for (style_suffix, glyphs) in STYLES {
                let content = render_text_graph_styled(&source, glyphs, key.width);
                std::fs::write(key.actual(style_suffix), content).unwrap();
            }
        }
        if option.cells {
            std::fs::write(option.cells_actual(), render_cells(&source)).unwrap();
        }
        std::fs::write(option.edges_actual(), render_edges(&source)).unwrap();
    }
}

fn create_output_dirs(path: &str) {
    let path = Path::new(path);
    std::fs::create_dir_all(path).unwrap();
}

/// 把測試用的 repo 複製到 `OUTPUT_DIR`，供人工檢查失敗的 graph 測試。
/// 預設不複製（所有 repo 加起來有數 MB）；設 `SERIE_TEST_DUMP_GRAPH_REPOS` 才執行。
fn copy_git_dir(path: &Path, name: &str) {
    if std::env::var_os("SERIE_TEST_DUMP_GRAPH_REPOS").is_none() {
        return;
    }
    let dst_path = format!("{OUTPUT_DIR}/{name}");
    if Path::new(&dst_path).is_dir() {
        std::fs::remove_dir_all(&dst_path).unwrap();
    }
    copy_dir(path, Path::new(&dst_path));
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let file_type = entry.file_type().unwrap();
        let to = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir(&entry.path(), &to);
        } else if file_type.is_file() {
            // 背景的 `git gc --auto` 可能在複製途中清掉 loose object，來源消失就略過。
            if let Err(e) = std::fs::copy(entry.path(), &to) {
                assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
            }
        } else {
            panic!("不支援複製 symlink：{}", entry.path().display());
        }
    }
}

/// Angular 的四個轉角跟 rounded 是一對一對應。Ascii 則額外把四個轉角
/// 全部折疊成 `+`，並把畫線字元也換掉。這些是寫死的對照表，不是從
/// `GlyphSet::resolve`/`from_style` 推導出來的——用推導的話會讓下面
/// 的不變性檢查變成套套邏輯（對照表寫錯跟 dispatch 寫錯可能剛好互相
/// 抵消，還是會測試通過）。
///
/// 可以放心整段字串替換：所有 golden snapshot 裡的每個 subject
/// 都是純 ASCII，而這裡的每個來源
/// 字元都是非 ASCII，所以這個替換絕不會誤傷 subject。如果未來的
/// fixture 新增了一個 subject 剛好含有這些字元之一，這個替換就會悄悄
/// 把它弄壞——真的發生的話，要重新驗證「subject 全是 ASCII」這個前提
/// 是否還成立。
const ANGULAR_SUBST: &[(char, char)] = &[('╭', '┌'), ('╮', '┐'), ('╰', '└'), ('╯', '┘')];
const ASCII_SUBST: &[(char, char)] = &[
    ('●', '*'),
    ('◯', 'o'),
    ('│', '|'),
    ('─', '-'),
    ('╭', '+'),
    ('╮', '+'),
    ('╰', '+'),
    ('╯', '+'),
    ('┬', '+'),
    ('┴', '+'),
    ('├', '+'),
    ('┤', '+'),
    ('┼', '+'),
    ('↓', 'v'),
    ('↑', '^'),
    ('…', '~'),
];

fn substitute(input: &str, table: &[(char, char)]) -> String {
    input
        .chars()
        .map(|c| {
            table
                .iter()
                .find(|(from, _)| *from == c)
                .map_or(c, |(_, to)| *to)
        })
        .collect()
}

fn assert_text_graphs(options: &[GenerateGraphOption]) {
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        update_text_snapshots(options);
        // 故意讓它失敗：更新模式的執行不算是驗證，如果這裡也回綠燈，
        // UPDATE_SNAPSHOTS=1 就有可能不小心殘留在 shell 裡，混進正常的
        // `cargo test` 執行，被誤判為真的測試通過。要拿掉這個環境變數
        // 重新執行一次，才是真正的驗證。
        panic!(
            "UPDATE_SNAPSHOTS was set: wrote/updated {} snapshot(s) under {SNAPSHOT_DIR}. \
             This run intentionally fails so it can't be mistaken for a real pass — \
             re-run `cargo test --test graph` without UPDATE_SNAPSHOTS to verify.",
            options.len() * WIDTHS.len()
        );
    }

    let mut errors = Vec::new();
    for option in options {
        for key in option.keys() {
            match compare_text_snapshot(key) {
                Ok(()) => {
                    // 只有在 rounded golden 本身先比對成功後，才檢查風格的
                    // 不變性——不然一個真正的 regression 會同時炸出三個
                    // 重複的失敗，反而把真正的原因埋掉。
                    for (suffix, table) in [("_angular", ANGULAR_SUBST), ("_ascii", ASCII_SUBST)] {
                        if let Err(e) = compare_style_invariant(key, suffix, table) {
                            errors.push(e);
                        }
                    }
                }
                Err(e) => errors.push(e),
            }
        }
        if option.cells {
            if let Err(e) = compare_snapshot_files(&option.cells_golden(), &option.cells_actual()) {
                errors.push(e);
            }
        }
        if let Err(e) = compare_snapshot_files(&option.edges_golden(), &option.edges_actual()) {
            errors.push(e);
        }
    }
    if !errors.is_empty() {
        panic!("{}", errors.join("\n"));
    }
}

fn update_text_snapshots(options: &[GenerateGraphOption]) {
    create_output_dirs(SNAPSHOT_DIR);
    for option in options {
        for key in option.keys() {
            let actual_file = key.actual("");
            let content = std::fs::read_to_string(&actual_file)
                .unwrap_or_else(|e| panic!("failed to read generated output {actual_file}: {e}"));
            std::fs::write(key.golden(), content).unwrap();
        }
        if option.cells {
            std::fs::copy(option.cells_actual(), option.cells_golden()).unwrap();
        }
        std::fs::copy(option.edges_actual(), option.edges_golden()).unwrap();
    }
}

fn compare_text_snapshot(key: SnapshotKey) -> Result<(), String> {
    compare_snapshot_files(&key.golden(), &key.actual(""))
}

fn compare_snapshot_files(snapshot_file: &str, actual_file: &str) -> Result<(), String> {
    let expected = std::fs::read_to_string(snapshot_file).map_err(|_| {
        format!(
            "missing snapshot {snapshot_file} — run \
             `UPDATE_SNAPSHOTS=1 cargo test --test graph` to generate it"
        )
    })?;

    let actual = std::fs::read_to_string(actual_file).unwrap();

    if actual == expected {
        return Ok(());
    }
    Err(snapshot_diff_message(
        &format!("text graph differs for {snapshot_file}"),
        actual_file,
        &expected,
        &actual,
    ))
}

/// 檢查 `{name}{suffix}.txt`（由 `generate_and_output_text_graphs` 產生，
/// 不是 golden 檔）是否等於套用了 `table` 之後的 rounded golden。只有
/// 在這個案例的 `compare_text_snapshot` 已經先通過之後才會呼叫。
fn compare_style_invariant(
    key: SnapshotKey,
    suffix: &str,
    table: &[(char, char)],
) -> Result<(), String> {
    let golden = std::fs::read_to_string(key.golden()).unwrap();
    let expected = substitute(&golden, table);

    let actual_file = key.actual(suffix);
    let actual = std::fs::read_to_string(&actual_file).unwrap();

    if actual == expected {
        return Ok(());
    }
    Err(snapshot_diff_message(
        &format!(
            "{suffix} substitution invariant differs for {}",
            key.golden()
        ),
        &actual_file,
        &expected,
        &actual,
    ))
}

fn snapshot_diff_message(label: &str, actual_file: &str, expected: &str, actual: &str) -> String {
    let mut msg = format!("{label}: see {actual_file}");

    let expected_lines: Vec<&str> = expected.lines().collect();
    let actual_lines: Vec<&str> = actual.lines().collect();
    if expected_lines.len() != actual_lines.len() {
        msg.push_str(&format!(
            "\n  line count: expected {}, actual {}",
            expected_lines.len(),
            actual_lines.len()
        ));
    }

    let diff_preview: String = expected_lines
        .iter()
        .zip(actual_lines.iter())
        .enumerate()
        .filter(|(_, (e, a))| e != a)
        .take(5)
        .map(|(i, (e, a))| format!("\n  line {}: expected {e:?}, actual {a:?}", i + 1))
        .collect();
    msg.push_str(&diff_preview);

    msg
}
