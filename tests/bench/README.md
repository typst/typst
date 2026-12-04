# typst-bench

A reproducible benchmark for the Typst compiler. For a deterministic corpus it
measures wall time, peak heap, peak RSS and layout iterations, stores the
results as JSON, compares two results and runs on every pull request.

```sh
cargo benchit list                          # cases, issues, scenarios
cargo benchit run                           # generated cases, small size, 5 runs each
cargo benchit run glossary --size full --runs 1
cargo benchit run prose --scenario edit
cargo benchit run --compare main            # also measure `main`, then compare
cargo benchit run glossary-unstable --typst-rev v0.14.2
cargo benchit compare old.json new.json
cargo benchit gen glossary --size full      # write the case for other tools
```

`cargo benchit` is an alias for `cargo run --release --package=typst-bench --`.
Always measure release builds. Debug timings are meaningless.

## Method

The parent process never compiles. Every sample runs in a fresh child process
(`typst-bench worker`), so comemo caches, the allocator peak and the RSS belong
to exactly that run. The parent starts the child, reads its one JSON line and
reaps it with `wait4`, which reports the resource usage of that child alone.
Samples are aggregated into median, minimum and maximum over `--runs` (default
5).

The in-process backend compiles in a world that only has the fonts embedded in
`typst-assets` (what the CLI has with `--ignore-system-fonts`) and a fixed date,
so results do not depend on the machine's fonts or the clock. Packages are not
supported.

## Metrics

| metric | meaning |
|---|---|
| `wall` | compile plus PDF export, in the child process. Excludes process start and world creation. For the CLI and docs backends it is the whole process, including startup, font loading and writing the output, so it is not comparable with in-process numbers. |
| `compile` | evaluation and all layout iterations (`typst::compile`) |
| `export` | PDF export |
| `edit` | `edit` scenario: median of 5 recompiles (with export) after the source text was edited in place and `comemo::evict(10)` ran, like `typst watch` |
| `iters` | layout iterations of the cold compile. Counted by a wrapper around `PagedDocument` that implements `Output`, so the compiler is untouched. 1 means no introspection changed, 5 is the limit and comes with a convergence warning. |
| `warns` | warnings of the cold compile |
| `heap peak` | maximum live heap bytes over the whole run (including the `edit` recompiles), from a counting `#[global_allocator]` in the bench binary. Counts requested bytes, not allocator overhead. Includes the world (library and fonts, a few MiB). |
| `heap kept` | live heap bytes after the cold compile while the document is still held. Includes the world and the memoization caches, which comemo keeps until `evict`. |
| `rss peak` | peak resident set size of the child, from `wait4`. Includes everything the allocator does not see (memory maps, thread stacks, allocator fragmentation). Linux and macOS only. |
| `pages` | pages of the document (in the JSON file) |

Timings include a few percent of allocator accounting overhead (two atomic
operations per allocation). Both sides of a comparison pay it equally.

RSS has one known inaccuracy. On Linux, a child inherits the peak RSS of its
parent at `fork`, so RSS peaks of a few MiB are a lower bound of what the
parent already had. The parent only orchestrates and is small, so this is
noise, not bias.

Wall time and RSS vary from run to run. `compare` marks a change of such a
metric with `~` when the min-max ranges of both results overlap. Heap and
iteration numbers barely vary (allocation order across threads moves the heap
by a fraction of a percent), so their deltas are never marked.

The runs of one result are measured back to back, so their range does not
include drift of the machine between two measurements. Comparing the same
commit with itself on a busy machine can show a time difference of 10 percent
that is not marked as noise. Treat time deltas below that as unproven and
compare heap and RSS first. Measure on an otherwise idle machine.

## Cases

| case | issue | content |
|---|---|---|
| `prose` | | outline, headings, paragraphs, footnotes. 30 pages small, 300 full. Has the `edit` scenario. |
| `table` | #8077 | a CSV file read with `csv()` into one table. 3k rows small, 100k full. |
| `paragraph` | #9076 | one paragraph with changing styles. 3k words small, 30k full. |
| `images` | #8984 | one JPEG per page, scaled to page width. 6 images of 1600x1200 small, 50 of 4000x3000 full. |
| `glossary` | #8611 | a glossary at the front with mutual references and back-reference page lists, used from the body. Converges. Has the `edit` scenario. |
| `glossary-unstable` | #8611 | the same, plus a state that flips on every iteration, so layout never converges. Runs 5 iterations and the convergence analysis. |
| `docs-pdf`, `docs-website` | | the Typst documentation, compiled by `typst-docs` (built on demand). Cold only. Not part of the default run because a run takes minutes and several GiB, name them to run them. |

Inputs are generated into `target/bench/corpus/<case>-<size>/` by deterministic
generators with a fixed seed and are reused while the generator version and
size match. The generated Typst only uses syntax that Typst 0.14 parses, so the
same input runs with older releases through `--typst` and `--typst-rev`.

`--size` is `small`, `full` or a factor of the full size, such as `0.1`.

### Reproducing #8611

`glossary` and `glossary-unstable` model a glossary in the style of
`glossarium`. Every `#gls("tK")` use is a context that reads a per-term
counter and emits a labelled metadata element. Every glossary entry queries
those labels and reads the page of each match, and references other entries
with `@entry-J`. Each of these is an introspection that the compiler records
for the convergence analysis, so the number of recorded introspections grows
with the number of uses.

The recorded introspections per layout iteration are about 50,000 at the small
size and about 1,000,000 at the full size. Measured with a temporary counter on
`subsink.introspections()` in `compile_impl`: 44.7k, 50.3k and 50.3k in the
three iterations at the small size, 0.88M and 0.99M (then converged in four
iterations) at the full size. Each `#gls` use records about 9 introspections
(per-term counter `get` and `final`, `here().page()`, the page counter, four
configuration states, and the `location().page()` of its back-reference), so
the count is roughly `9.3 * uses`, with `uses = paragraphs * 5`. See
`glossary_shape` in `src/cases.rs`. Every use also adds to the layout, so the
full glossary is a document of about 1,800 pages that needs several GiB.

The glossary entries only list the first eight pages of a term. That bounds
their height, so the glossary at the front converges in three to four
iterations instead of oscillating near the limit of five.

```sh
cargo benchit run glossary glossary-unstable --size full --runs 1
cargo benchit run glossary-unstable --size full --runs 1 --typst-rev v0.14.2
```

The CLI backend reports wall time and peak RSS only.

## Results

`run` writes `target/bench/results/<commit>[-dirty]-<size>[-cli].json` and
prints the path. That directory is the trend archive. The format is stable and
versioned (`"schema": 1`):

```json
{
  "schema": 1, "commit": "...", "dirty": false, "date": "2026-01-01T00:00:00Z",
  "host": { "os": "linux", "arch": "x86_64", "cpus": 8 },
  "size": "small", "runs": 5, "backend": "in-process",
  "entries": [{
    "case": "glossary", "scenario": "cold",
    "samples": [{ "wall_ms": 0.0, "compile_ms": 0.0, "export_ms": 0.0, "edit_ms": null,
                  "iterations": 3, "warnings": 0, "heap_peak": 0, "heap_retained": 0,
                  "rss_peak": 0, "pages": 0 }],
    "summary": { "wall_ms": { "median": 0.0, "min": 0.0, "max": 0.0 } }
  }]
}
```

Metrics that a backend cannot measure are `null` in `samples` and absent from
`summary`. `--markdown PATH` writes a GitHub-flavored table.

## Comparing

- `cargo benchit compare OLD.json NEW.json` joins two result files on case and
  scenario and shows old, new and the relative change for each metric.
- `--compare REV` measures the current tree, then checks out `REV` into a
  detached worktree below `target/bench/rev/`, builds and runs the benchmark
  there (in `target/bench/target`, so the current binaries are left alone) and
  prints the comparison. `REV` has to contain this crate. For older revisions
  use `--typst-rev REV`, which builds `typst-cli` there and measures it as a
  subprocess.
- `--typst BIN` measures any `typst` binary.

The worktrees are reused between runs. Remove them with
`git worktree remove --force target/bench/rev/<sha>`.

## CI

`.github/workflows/bench.yml` runs on pull requests. It compares the pull
request with its base branch on the same runner (as soon as the base branch has
this crate), publishes the table in the job summary, uploads the JSON and
markdown as an artifact and posts or updates one comment on the pull request.
The comment is skipped for forks. The job never fails because of a regression:
shared runners are noisy, and a threshold needs a few weeks of data first.
