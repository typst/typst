use std::collections::HashSet;
use std::fmt::{self, Debug, Display, Formatter};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;
use typst::foundations::Bytes;

#[test]
fn test_help() {
    let output = exec().arg("--help").must_succeed();
    output
        .stdout
        .must_contain("Compiles an input file")
        .must_contain("https://typst.app/docs/tutorial/");
}

#[test]
fn test_compile_pdf() {
    let project = tempfs();
    let title = "Hello from CLI";
    let hello = project.write("hello.typ", format!("#set document(title: \"{title}\")"));
    exec().arg("compile").arg(&hello).must_succeed();
    project.read("hello.pdf").must_start_with("%PDF").must_contain(title);
}

#[test]
fn test_compile_pdf_version() {
    let project = tempfs();
    let output = exec().arg("--version").must_succeed();
    let version = output
        .stdout
        .lines()
        .flat_map(|line| line.split_whitespace())
        .nth(1)
        .unwrap();
    let hello = project.write("hello.typ", "Hi");
    exec().arg("compile").arg(&hello).must_succeed();
    project
        .read("hello.pdf")
        .must_contain(format!("/Creator(Typst {version})").as_bytes());
}

#[test]
fn test_compile_pdf_tagged_and_pages() {
    let project = tempfs();
    let hello = project.write("hello.typ", "");
    let output = exec()
        .arg("compile")
        .arg("--pdf-tagged")
        .arg("--pages=1")
        .arg(&hello)
        .must_fail();
    output
        .stderr
        .must_contain("cannot enable PDF tags when exporting a page range");
}

#[test]
fn test_compile_pages_warning_untagged() {
    let project = tempfs();
    let hello = project.write("hello.typ", "");
    let output = exec().arg("compile").arg("--pages=1").arg(&hello).must_succeed();
    output
        .stderr
        .must_contain("using `--pages` implies `--pdf-tagged=false`");
}

#[test]
fn test_compile_pdf_untagged_and_accessible_standard() {
    let project = tempfs();
    let hello = project.write("hello.typ", "");
    let output = exec()
        .arg("compile")
        .arg("--pdf-tagged=false")
        .arg("--pdf-standard=a-3a")
        .arg(&hello)
        .must_fail();
    output
        .stderr
        .must_contain("cannot disable PDF tags when exporting a PDF/A-3a document");
}

#[test]
fn test_compile_no_pdf_tags_deprecated() {
    let project = tempfs();
    let hello = project.write("hello.typ", "");
    let output = exec().arg("compile").arg("--no-pdf-tags").arg(&hello).must_succeed();
    output.stderr.must_contain("`--no-pdf-tags` is deprecated");
}

#[test]
fn test_compile_png_default_ppi() {
    let project = tempfs();

    let assert_size = |width: u32, height: u32| {
        let size = image::image_dimensions(project.path().join("hello.png")).unwrap();
        assert_eq!(size, (width, height));
    };

    // The default resolution is 144 pixels per inch.
    let hello = project.write("hello.typ", "#page(width: 2in, height: 1in)[]");
    exec().arg("compile").arg(&hello).arg("--format=png").must_succeed();
    assert_size(144 * 2, 144);

    // Specify via CLI.
    exec()
        .arg("compile")
        .arg(&hello)
        .arg("--format=png")
        .arg("--ppi=300")
        .must_succeed();
    assert_size(300 * 2, 300);

    // Specify in the style chain.
    let hello = project.write(
        "hello.typ",
        "#set format.png(ppi: 300)\n#page(width: 2in, height: 1in)[]",
    );
    exec().arg("compile").arg(&hello).arg("--format=png").must_succeed();
    assert_size(300 * 2, 300);

    // Specify in the style chain multiple times.
    let hello = project.write(
        "hello.typ",
        "#set format.png(ppi: 300)\n#set format.png(ppi: 600)\n#page(width: 2in, height: 1in)[]",
    );
    exec().arg("compile").arg(&hello).arg("--format=png").must_succeed();
    assert_size(600 * 2, 600);

    // CLI overrides the style chain.
    exec()
        .arg("compile")
        .arg(&hello)
        .arg("--format=png")
        .arg("--ppi=144")
        .must_succeed();
    assert_size(144 * 2, 144);
}

#[test]
fn test_eval() {
    let output = exec().arg("eval").arg("1+2").must_succeed();
    output.stdout.must_match_lines(["3"]);

    let output = exec()
        .arg("eval")
        .arg("--format=raw")
        .arg("bytes((1,2,3,0xff))")
        .must_succeed();
    assert_eq!(output.stdout.0, b"\x01\x02\x03\xff");

    // Trailing newline.
    let output = exec().arg("eval").arg("str(42)").must_succeed();
    assert_eq!(output.stdout.0, b"\"42\"\n");

    // No trailing newline.
    let output = exec().arg("eval").arg("--format=raw").arg("str(42)").must_succeed();
    assert_eq!(output.stdout.0, b"42");

    // Unsupported type.
    let output = exec().arg("eval").arg("--format=raw").arg("42").must_fail();
    output.stderr.must_contain("cannot print integer in raw format");
}

#[test]
fn test_eval_format() {
    // Default format (JSON).
    let output = exec().arg("eval").arg("(1, 2, 3, 4)").must_succeed();
    output.stdout.must_match_lines(["[1,2,3,4]"]);

    // JSON manually specified.
    let output = exec()
        .arg("eval")
        .args(["(1, 2, 3, 4)", "--format", "json"])
        .must_succeed();
    output.stdout.must_match_lines(["[1,2,3,4]"]);

    // YAML manually specified.
    let output = exec()
        .arg("eval")
        .args(["(1, 2, 3, 4)", "--format", "yaml"])
        .must_succeed();
    output.stdout.must_match_lines(["- 1", "- 2", "- 3", "- 4"]);
}

#[test]
fn test_eval_output() {
    let project = tempfs();

    // Named path.
    let output = exec()
        .args(["eval", "(1, 2, 3, 4)", "-o"])
        .arg(project.resolve("foo.json"))
        .must_succeed();
    output.stdout.must_be_empty();
    output.stderr.must_be_empty();
    project.read("foo.json").must_match_lines(["[1,2,3,4]"]);

    // Output to stdout.
    let output = exec().args(["eval", "(1, 2, 3, 4)", "-o", "-"]).must_succeed();
    output.stdout.must_match_lines(["[1,2,3,4]"]);
    output.stderr.must_be_empty();
}

#[test]
fn test_eval_infer_format() {
    let project = tempfs();

    // Unknown extension (default format).
    exec()
        .args(["eval", "(1, 2, 3, 4)", "-o"])
        .arg(project.resolve("foo.extension"))
        .must_fail()
        .stderr
        .must_contain("could not infer output format");

    // Unknown extension, default format overwritten.
    exec()
        .args(["eval", "(1, 2, 3, 4)", "--format", "yaml", "-o"])
        .arg(project.resolve("foo.extension"))
        .must_succeed();
    project
        .read("foo.extension")
        .must_match_lines(["- 1", "- 2", "- 3", "- 4"]);

    // JSON inferred.
    exec()
        .args(["eval", "(1, 2, 3, 4)", "-o"])
        .arg(project.resolve("foo.json"))
        .must_succeed();
    project.read("foo.json").must_match_lines(["[1,2,3,4]"]);

    // YAML inferred (1).
    exec()
        .args(["eval", "(1, 2, 3, 4)", "-o"])
        .arg(project.resolve("foo.yaml"))
        .must_succeed();
    project
        .read("foo.yaml")
        .must_match_lines(["- 1", "- 2", "- 3", "- 4"]);

    // YAML inferred (2).
    exec()
        .args(["eval", "(1, 2, 3, 4)", "-o"])
        .arg(project.resolve("foo.yml"))
        .must_succeed();
    project.read("foo.yml").must_match_lines(["- 1", "- 2", "- 3", "- 4"]);

    // YAML overwritten.
    exec()
        .args(["eval", "(1, 2, 3, 4)", "--format", "yaml", "-o"])
        .arg(project.resolve("foo.json"))
        .must_succeed();
    project
        .read("foo.json")
        .must_match_lines(["- 1", "- 2", "- 3", "- 4"]);

    // JSON overwritten.
    exec()
        .args(["eval", "(1, 2, 3, 4)", "--format=json", "-o"])
        .arg(project.resolve("foo.yml"))
        .must_succeed();
    project.read("foo.yml").must_match_lines(["[1,2,3,4]"]);

    // Raw set.
    exec()
        .args(["eval", "\"foo\"", "--format=raw", "-o"])
        .arg(project.resolve("foo.raw"))
        .must_succeed();
    assert_eq!(project.read("foo.raw").0, b"foo");
}

#[test]
fn test_fonts_embedded() {
    let output = exec().arg("fonts").arg("--ignore-system-fonts").must_succeed();
    output.stdout.must_match_lines([
        "DejaVu Sans Mono",
        "Libertinus Serif",
        "New Computer Modern",
        "New Computer Modern Math",
    ]);
}

#[test]
fn test_fonts_empty_path() {
    let fonts = tempfs();
    let data = typst_dev_assets::fonts().next().unwrap();
    let family = typst::text::Font::new(Bytes::new(data), 0)
        .unwrap()
        .info()
        .family
        .clone();
    fonts.write("test.ttf", data);

    let output = exec()
        .current_dir(fonts.path())
        .env("TYPST_FONT_PATHS", fonts.path())
        .arg("fonts")
        .arg("--ignore-embedded-fonts")
        .arg("--ignore-system-fonts")
        .must_succeed();
    output.stdout.must_match_lines([family.as_str()]);

    let output = exec()
        .current_dir(fonts.path())
        .env("TYPST_FONT_PATHS", fonts.path())
        .arg("fonts")
        .arg("--ignore-embedded-fonts")
        .arg("--ignore-system-fonts")
        .arg("--font-path")
        .arg("")
        .must_succeed();
    output.stdout.must_match_lines([]);
}

#[test]
fn test_fonts_path() {
    let fonts = tempfs();
    let mut expected = HashSet::new();
    for (i, data) in typst_dev_assets::fonts().enumerate() {
        let font = typst::text::Font::new(Bytes::new(data), 0).unwrap();
        fonts.write(format!("{i}.ttf"), data);
        expected.insert(font.info().family.clone());
    }
    let output = exec()
        .arg("fonts")
        .arg("--ignore-embedded-fonts")
        .arg("--ignore-system-fonts")
        .arg("--font-path")
        .arg(fonts.path())
        .must_succeed();
    let found = output
        .stdout
        .lines()
        .map(|line| line.to_string())
        .collect::<HashSet<_>>();
    assert_eq!(found, expected);
}

/// Writes a font mirror that offers the first dev font as `Mirrored Font`.
fn font_mirror() -> TempFs {
    let mirror = tempfs();
    mirror.write(
        "index.json",
        r#"[{"id": "mirrored-font", "family": "Mirrored Font", "weights": [400],
             "styles": ["normal"], "license": "OFL-1.1", "type": "google"}]"#,
    );
    mirror.write(
        "ofl/mirroredfont/METADATA.pb",
        "fonts {\n  style: \"normal\"\n  weight: 400\n  filename: \"Mirrored.ttf\"\n}\n",
    );
    mirror.write(
        "ofl/mirroredfont/Mirrored.ttf",
        typst_dev_assets::fonts().next().unwrap(),
    );
    mirror
}

#[test]
fn test_compile_download_fonts() {
    let project = tempfs();
    let mirror = font_mirror();
    let hello = project.write("hello.typ", "#set text(font: \"Mirrored Font\")\nHello");
    let compile = || {
        let mut command = exec();
        command
            .arg("compile")
            .arg("--ignore-system-fonts")
            .arg("--ignore-embedded-fonts")
            .arg("--font-mirror")
            .arg(mirror.path())
            .arg(&hello);
        command
    };

    let output = compile().must_succeed();
    output.stderr.must_contain("unknown font family: mirrored font");
    project.read("hello.pdf").must_not_contain("/FontDescriptor");

    let output = compile().arg("--download-fonts").must_succeed();
    output.stderr.must_not_contain("warning");
    project.read("hello.pdf").must_contain("/FontDescriptor");
}

#[test]
fn test_fonts_download_fonts() {
    let mirror = font_mirror();
    let fonts = tempfs();
    let data = typst_dev_assets::fonts().nth(1).unwrap();
    let installed = typst::text::Font::new(Bytes::new(data), 0)
        .unwrap()
        .info()
        .family
        .clone();
    fonts.write("installed.ttf", data);
    mirror.write(
        "index.json",
        format!(
            r#"[{{"id": "mirrored-font", "family": "Mirrored Font", "weights": [400],
                  "styles": ["normal"], "license": "OFL-1.1", "type": "google"}},
                {{"id": "installed", "family": "{installed}", "weights": [400],
                  "styles": ["normal"], "license": "OFL-1.1", "type": "google"}}]"#
        ),
    );

    let output = exec()
        .arg("fonts")
        .arg("--variants")
        .arg("--ignore-system-fonts")
        .arg("--ignore-embedded-fonts")
        .arg("--font-path")
        .arg(fonts.path())
        .arg("--download-fonts")
        .arg("--font-mirror")
        .arg(mirror.path())
        .must_succeed();
    let stdout = String::from_utf8_lossy(&output.stdout.0).into_owned();
    let downloads = stdout.matches("(Download)").count();
    assert_eq!(downloads, 1, "only the missing family is offered:\n{stdout}");
    assert!(stdout.contains("Mirrored Font"), "{stdout}");
    assert!(stdout.contains("installed.ttf"), "{stdout}");
}

#[test]
fn test_info() {
    let output = exec().arg("info").must_succeed();
    output.stderr.must_start_with("Version");
}

#[test]
fn test_deps() {
    let project = tempfs();
    let main = project.write("main.typ", "#image(\"tiger.jpg\")");
    project.write("tiger.jpg", typst_dev_assets::get_by_name("tiger.jpg").unwrap());
    let output = exec().arg("compile").arg(main).arg("--deps").arg("-").must_succeed();
    output.stdout.must_contain("tiger.jpg").must_contain("main.typ");
}

#[test]
fn test_path_resolved() {
    let project = tempfs();
    let main = project.write("main.typ", "#include \"dir/a.typ\"");
    project.write("dir/a.typ", "#include \"/dir/b.typ\"");
    project.write("dir/b.typ", "#import \"../utils.typ\": f; #f()!");
    project.write("utils.typ", "#let f() = panic(42)");
    let output = exec().arg("compile").arg(&main).must_fail();
    output.stderr.must_contain("error: panicked with: 42");
}

#[test]
fn test_path_unresolved() {
    let project = tempfs();
    let main = project.write("main.typ", "#include \"other.typ\"");
    let output = exec().arg("compile").arg(&main).must_fail();
    output
        .stderr
        .must_contain("error: file not found")
        .must_contain("#include \"other.typ\"");
}

#[test]
fn test_path_project_root() {
    let project = tempfs();
    let main = project.write("src/main.typ", "#include \"/a.typ\"");
    project.write("a.typ", "#panic(42)");
    let output = exec()
        .arg("compile")
        .arg(&main)
        .arg("--root")
        .arg(project.path())
        .must_fail();
    output.stderr.must_contain("error: panicked with: 42");
}

#[test]
fn test_package_resolved() {
    let project = tempfs();
    let package = tempfs();
    let main = project.write("main.typ", "#import \"@local/demo:0.1.0\": f; #f()");
    package.write(
        "local/demo/0.1.0/typst.toml",
        r#"[package]
           name = "demo"
           version = "0.1.0"
           entrypoint = "lib.typ""#,
    );
    package.write("local/demo/0.1.0/lib.typ", "#import \"utils.typ\": f");
    package.write("local/demo/0.1.0/utils.typ", "#let f() = panic(42)");
    let output = exec()
        .arg("compile")
        .arg(&main)
        .arg("--package-path")
        .arg(package.path())
        .must_fail();
    output.stderr.must_contain("error: panicked with: 42");
}

#[test]
fn test_logs() {
    let project = tempfs();
    let package = tempfs();
    let main = project.write(
        "main.typ",
        "#import \"@local/demo:0.1.0\": f; #f(); #log(\"project log\")",
    );
    package.write(
        "local/demo/0.1.0/typst.toml",
        r#"[package]
           name = "demo"
           version = "0.1.0"
           entrypoint = "lib.typ""#,
    );
    package.write(
        "local/demo/0.1.0/lib.typ",
        "#let f() = { log(\"package log\"); warn(\"package warning\") }",
    );
    let compile = |logs: &[&str]| {
        exec()
            .arg("compile")
            .arg(&main)
            .arg("--package-path")
            .arg(package.path())
            .args(logs)
            .must_succeed()
            .stderr
    };

    compile(&[])
        .must_contain("note: project log")
        .must_not_contain("note: package log")
        .must_contain("warning: package warning");
    compile(&["--logs", "all"])
        .must_contain("note: project log")
        .must_contain("note: package log")
        .must_contain("warning: package warning");
    compile(&["--logs", "none"])
        .must_not_contain("note: project log")
        .must_not_contain("note: package log")
        .must_contain("warning: package warning");
}

#[test]
fn test_package_unresolved() {
    let project = tempfs();
    let package = tempfs();
    let main = project.write("main.typ", "#import \"@local/demo:0.1.0\": f; #f()");
    let output = exec()
        .arg("compile")
        .arg(&main)
        .arg("--package-path")
        .arg(package.path())
        .must_fail();
    output
        .stderr
        .must_contain("error: package not found (searched for @local/demo:0.1.0)");
}

#[test]
fn test_path_to_package() {
    let project = tempfs();
    let package = tempfs();
    let main = project.write(
        "main.typ",
        "#import \"@local/demo:0.1.0\": g
         #let x = g(path(\"a.typ\")) // from project
         #let y = g(\"a.typ\")       // from package
         #panic((x, y))",
    );
    project.write("a.typ", "#let f() = 7");
    package.write(
        "local/demo/0.1.0/typst.toml",
        r#"[package]
           name = "demo"
           version = "0.1.0"
           entrypoint = "lib.typ""#,
    );
    package.write("local/demo/0.1.0/lib.typ", "#let g(p) = { import p: f; f() }");
    package.write("local/demo/0.1.0/a.typ", "#let f() = 42");
    let output = exec()
        .arg("compile")
        .arg(&main)
        .arg("--package-path")
        .arg(package.path())
        .must_fail();
    output.stderr.must_contain("error: panicked with: (7, 42)");
}

#[test]
fn test_template_path_escapes() {
    let package = tempfs();
    package.write(
        "local/escaping/0.1.0/typst.toml",
        r#"[package]
           name = "escaping"
           version = "0.1.0"
           entrypoint = "lib.typ"

           [template]
           path = "../escaping"
           entrypoint = "main.typ""#,
    );
    let output = exec()
        .arg("init")
        .arg("@local/escaping:0.1.0")
        .arg("--package-path")
        .arg(package.path())
        .must_fail();
    output
        .stderr
        .must_contain("error: package manifest is malformed (path escapes root)");
}

#[test]
fn test_template_path_absolute() {
    let project = tempfs();
    let package = tempfs();
    package.write(
        "local/absolute/0.1.0/typst.toml",
        r#"[package]
           name = "absolute"
           version = "0.1.0"
           entrypoint = "lib.typ"

           [template]
           path = "/template"
           entrypoint = "main.typ""#,
    );
    package.write("local/absolute/0.1.0/template/main.typ", "Hello");
    exec()
        .arg("init")
        .arg("@local/absolute:0.1.0")
        .arg(project.path().join("project"))
        .arg("--package-path")
        .arg(package.path())
        .must_succeed();
    project.read("project/main.typ").must_match_lines(["Hello"]);
}

#[test]
fn test_network_access_hint() {
    // Using a CLI test because the error message differs across operating
    // systems. If the test runner could handle that, we could migrate to a
    // normal test.
    let project = tempfs();
    let main = project.write("main.typ", "#image(\"https://example.org/image.png\")");
    let output = exec().arg("compile").arg(main).must_fail();
    output.stderr.must_contain("hint: network access is not supported");
}

#[test]
fn test_tracepoints() {
    let project = tempfs();
    let main = project.write(
        "main.typ",
        r#"#show strong: _ => include "chap" + "ter1.typ"
           *Slightly unusual
            strong text*"#,
    );
    project.write(
        "chapter1.typ",
        r#"#import "system.typ": my-figure
           #my-figure(
             "tigers.jpg"
           )"#,
    );
    project.write("system.typ", "#let my-figure(p) = image(p)");
    let output = exec().arg("compile").arg(&main).must_fail();
    output
        .stderr
        .must_contain("while calling `my-figure` at")
        .must_contain("chapter1.typ:2:12")
        .must_contain("my-figure(…)");
    output
        .stderr
        .must_contain("while including `chapter1.typ` at")
        .must_contain("main.typ:1:19")
        .must_contain(r#"include "chap" + "ter1.typ""#);
    output
        .stderr
        .must_contain("while calling function")
        .must_contain("main.typ:1:1")
        .must_contain("show strong:");
    output
        .stderr
        .must_contain("while showing strong element at")
        .must_contain("main.typ:2:11")
        .must_contain("*Slightly unusual…*");
}

#[test]
fn test_tracepoints_of_bare_show() {
    let project = tempfs();
    let main = project.write(
        "main.typ",
        "#let foo(body) = panic()
         #show: foo",
    );
    let output = exec().arg("compile").arg(&main).must_fail();
    output
        .stderr
        .must_contain("while calling `foo`")
        .must_contain("main.typ:2:1")
        .must_contain("show: foo");
}

#[test]
fn test_tracepoints_of_panic_in_show_rule() {
    let project = tempfs();
    let main = project.write(
        "main.typ",
        "#show strong: _ => panic()
         *strong*",
    );
    let output = exec().arg("compile").arg(&main).must_fail();
    // The tracepoint is filtered out, because its span overlaps with the
    // `panic()` call.
    output.stderr.must_not_contain("while calling function");
    output
        .stderr
        .must_contain("while showing strong element at")
        .must_contain("main.typ:2:9")
        .must_contain("*strong*");
}

#[test]
fn test_check_reports_errors_without_exporting() {
    let project = tempfs();
    let main =
        project.write("main.typ", "#text(font: \"Unknown Font\")[A]\n#panic(\"oh no\")");
    exec()
        .arg("check")
        .arg(&main)
        .must_fail()
        .stderr
        .must_contain("panicked with: oh no")
        .must_contain("warning: unknown font family: unknown font");
    assert!(!project.resolve("main.pdf").exists());
}

#[test]
fn test_check_lint() {
    let project = tempfs();
    let main =
        project.write("main.typ", "#let draft = true\n#if draft { set text(red) }");
    exec().arg("check").arg(&main).must_succeed().stderr.must_be_empty();
    exec()
        .arg("check")
        .arg("--lint")
        .arg("--diagnostic-format=short")
        .arg(&main)
        .must_succeed()
        .stderr
        .must_contain(
            "main.typ:2:12: warning[if-set]: `set` inside `if` has no effect outside the block",
        );
}

#[test]
fn test_check_lint_config() {
    let project = tempfs();
    let main =
        project.write("main.typ", "#{ let x = 1 }\n#text(font: \"Unknown Font\")[A]");
    project.write(
        "typst.toml",
        "[tool.lint]\nunused-binding = \"allow\"\nunknown-font = \"error\"",
    );
    exec()
        .arg("check")
        .arg("--lint")
        .arg(&main)
        .must_fail()
        .stderr
        .must_contain("error[unknown-font]: unknown font family: unknown font")
        .must_not_contain("unused-binding");

    project.write("typst.toml", "[tool.lint]\nunused-bindings = \"allow\"");
    exec()
        .arg("check")
        .arg("--lint")
        .arg(&main)
        .must_fail()
        .stderr
        .must_contain("unknown lint rule `unused-bindings`");
}

#[test]
fn test_check_list_lints() {
    exec()
        .args(["check", "--list-lints"])
        .must_succeed()
        .stdout
        .must_contain("if-set")
        .must_contain("unreferenced-label   allow");
}

#[test]
fn test_target_available() {
    let project = tempfs();
    let main = project.write("main.typ", "#context target()");
    exec().arg("compile").arg(&main).must_succeed();
}

#[test]
fn test_compile_output_profile() {
    let project = tempfs();
    let main = project.write("main.typ", "#rect(fill: cmyk(10%, 20%, 30%, 0%))");
    exec()
        .arg("compile")
        .arg("--output-profile")
        .arg(synthetic_cmyk_profile())
        .arg(&main)
        .must_succeed();
    project.read("main.pdf").must_contain("/ICCBased");
}

#[test]
fn test_compile_soft_proof() {
    let project = tempfs();
    let main = project.write("main.typ", "#rect(fill: rgb(\"#0000ff\"))");
    exec()
        .arg("compile")
        .arg(&main)
        .arg(project.resolve("plain.svg"))
        .must_succeed();
    project.read("plain.svg").must_contain("#0000ff");

    exec()
        .arg("compile")
        .arg("--soft-proof")
        .arg("--output-profile")
        .arg(synthetic_cmyk_profile())
        .arg(&main)
        .arg(project.resolve("proof.svg"))
        .must_succeed();
    project.read("proof.svg").must_not_contain("#0000ff");

    // The profile can also come from the document.
    project.write("press.icc", std::fs::read(synthetic_cmyk_profile()).unwrap());
    let from_doc = project.write(
        "doc.typ",
        "#set pdf(output-profile: read(\"press.icc\", encoding: none))\n\
         #rect(fill: rgb(\"#0000ff\"))",
    );
    exec()
        .arg("compile")
        .arg("--soft-proof")
        .arg(&from_doc)
        .arg(project.resolve("doc.svg"))
        .must_succeed();
    project.read("doc.svg").must_not_contain("#0000ff");
}

#[test]
fn test_compile_soft_proof_without_profile() {
    let project = tempfs();
    let main = project.write("main.typ", "");
    exec()
        .arg("compile")
        .arg("--soft-proof")
        .arg(&main)
        .arg(project.resolve("main.png"))
        .must_fail()
        .stderr
        .must_contain("cannot soft proof without an output profile");
}

/// The synthetic CMYK profile of the test suite.
fn synthetic_cmyk_profile() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/synthetic-cmyk.icc")
}

/// Executes a command with the Typst CLI.
fn exec() -> Command {
    Command::new(env!("CARGO_BIN_EXE_typst"))
}

trait CommandExt {
    fn must_succeed(&mut self) -> TestOutput;
    fn must_fail(&mut self) -> TestOutput;
}

impl CommandExt for Command {
    #[track_caller]
    fn must_succeed(&mut self) -> TestOutput {
        let output = self.output().unwrap();
        assert!(
            output.status.success(),
            "process failed ({}):\n{}",
            output.status,
            Stream(output.stderr),
        );
        output.into()
    }

    #[track_caller]
    fn must_fail(&mut self) -> TestOutput {
        let output = self.output().unwrap();
        assert!(!output.status.success(), "process succeeded ({})", output.status);
        output.into()
    }
}

struct TestOutput {
    stdout: Stream,
    stderr: Stream,
}

impl From<Output> for TestOutput {
    fn from(value: Output) -> Self {
        Self {
            stdout: Stream(value.stdout),
            stderr: Stream(value.stderr),
        }
    }
}

#[track_caller]
fn tempfs() -> TempFs {
    TempFs(tempfile::tempdir().unwrap())
}

struct TempFs(TempDir);

impl TempFs {
    fn path(&self) -> &Path {
        self.0.path()
    }

    fn resolve(&self, path: impl AsRef<Path>) -> PathBuf {
        self.path().join(path)
    }

    #[track_caller]
    fn write(&self, path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> PathBuf {
        let full = self.resolve(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&full, data).unwrap();
        full
    }

    #[track_caller]
    fn read(&self, path: impl AsRef<Path>) -> Stream<Vec<u8>> {
        Stream(std::fs::read(self.resolve(path)).unwrap())
    }
}

struct Stream<T = Vec<u8>>(T);

impl<T: AsRef<[u8]>> Stream<T> {
    #[track_caller]
    fn must_contain(&self, data: impl Debug + AsRef<[u8]>) -> &Self {
        assert!(self.contains(data.as_ref()), "{self:?} did not contain {data:?}");
        self
    }

    #[track_caller]
    fn must_not_contain(&self, data: impl Debug + AsRef<[u8]>) -> &Self {
        assert!(!self.contains(data.as_ref()), "{self:?} did contain {data:?}");
        self
    }

    #[track_caller]
    fn must_start_with(&self, data: impl Debug + AsRef<[u8]>) -> &Self {
        assert!(
            self.0.as_ref().starts_with(data.as_ref()),
            "{self:?} did not start with {data:?}",
        );
        self
    }

    #[track_caller]
    fn must_match_lines<'s>(&self, lines: impl IntoIterator<Item = &'s str>) -> &Self {
        assert_eq!(
            self.lines().collect::<Vec<_>>(),
            lines.into_iter().collect::<Vec<_>>(),
        );
        self
    }

    #[track_caller]
    fn must_be_empty(&self) -> &Self {
        assert!(self.0.as_ref().is_empty(), "{self:?} is not empty");
        self
    }

    fn contains(&self, data: impl AsRef<[u8]>) -> bool {
        memchr::memmem::find(self.0.as_ref(), data.as_ref()).is_some()
    }

    fn lines(&self) -> impl Iterator<Item = &str> {
        str::from_utf8(self.0.as_ref())
            .unwrap_or_else(|_| panic!("{self} is not valid utf-8"))
            .lines()
    }
}

impl<T: AsRef<[u8]>> Debug for Stream<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&String::from_utf8_lossy(self.0.as_ref()), f)
    }
}

impl<T: AsRef<[u8]>> Display for Stream<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&String::from_utf8_lossy(self.0.as_ref()), f)
    }
}
