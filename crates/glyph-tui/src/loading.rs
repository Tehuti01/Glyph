//! Loading-line engine — context-aware divine + coder humor.
//!
//! Lines are chosen by operation class, not at random — so they always fit the moment.
//! Each carries the ⟁ mark and a spectrum spinner.

use rand::Rng;
use glyph_config::palette;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

/// Operation classes — determines which joke bank to draw from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpClass {
    CompileRust,
    InstallNpm,
    RunTests,
    GitPush,
    BigRefactor,
    Thinking,
    Deploy,
    SearchLarge,
    DbMigrate,
    Download,
    General,
}

impl OpClass {
    /// Map a tool name to an operation class for contextual loading lines.
    pub fn from_tool_name(name: &str) -> Self {
        match name {
            n if n.starts_with("build") || n.starts_with("compile") || n == "typecheck" => {
                OpClass::CompileRust
            }
            n if n.contains("install") || n.contains("npm") || n.contains("package") => {
                OpClass::InstallNpm
            }
            n if n.starts_with("test") || n == "lint" => OpClass::RunTests,
            n if n.starts_with("git_push") => OpClass::GitPush,
            n if n.contains("refactor")
                || n.contains("rename")
                || n.contains("extract")
                || n.contains("move_file") =>
            {
                OpClass::BigRefactor
            }
            n if n.contains("think") || n.contains("plan") || n.contains("summarize") => {
                OpClass::Thinking
            }
            n if n.contains("deploy") || n.contains("docker") || n.contains("k8s") => {
                OpClass::Deploy
            }
            n if n.starts_with("search") || n.starts_with("grep") || n.starts_with("find") => {
                OpClass::SearchLarge
            }
            n if n.contains("migrate") || n.contains("sql") || n.contains("db") => {
                OpClass::DbMigrate
            }
            n if n.contains("download") || n.contains("fetch") || n.contains("http") => {
                OpClass::Download
            }
            _ => OpClass::General,
        }
    }
}

/// The loading line bank — hardcoded for instant access, no file I/O needed.
static BANK: &[(&str, &[&str])] = &[
    (
        "compile_rust",
        &[
            "Negotiating peace with the borrow checker…",
            "Proving to rustc that we are, in fact, sane…",
            "Lifetime elision: an act of faith…",
            "Monomorphizing your generics into the void…",
            "The trait bounds have spoken…",
            "Appeasing the orphan rule gods…",
            "unsafe { trust_me_bro() }…",
            "Flattening a tower of Result<Option<Result<T>>>…",
            "Telling the compiler what it already knows…",
            "Zero-cost abstractions: free as in speech, not as in lunch…",
        ],
    ),
    (
        "install_npm",
        &[
            "Summoning 1,400 dependencies from the void…",
            "Downloading a modest fraction of the internet…",
            "node_modules expands toward heat death…",
            "The left-pad of faith…",
            "Resolving peer dependencies across 7 parallel universes…",
            "npm audit: listing the vulnerabilities you'll ignore…",
            "Building native modules with fingers crossed…",
            "Hoisting packages into the astral plane…",
            "lockfile drift detected: the universe shifts…",
            "One does not simply npm install…",
        ],
    ),
    (
        "run_tests",
        &[
            "Offering sacrifices to the green checkmark…",
            "Asking the tests to be gentle…",
            "Schrödinger's suite — passing and failing at once…",
            "Asserting truth in an uncertain world…",
            "The test oracle gazes upon your code…",
            "Flaky test detected: appealing to a higher power…",
            "Coverage report: how much of the iceberg can you see?…",
            "Mocking the dependencies, mocking the developer…",
            "Integration test: where unit tests go to grow up…",
            "Red, green, refactor: the eternal cycle…",
        ],
    ),
    (
        "git_push",
        &[
            "Transmitting glyphs to the remote temple…",
            "Ascending the commits to origin/main…",
            "Force-push? Not on my watch…",
            "The remote accepts your offering…",
            "Rebasing reality before the push…",
            "Compressing objects: the universe grows smaller…",
            "Writing refs: carving names into stone…",
            "Pre-push hook: the gatekeeper stirs…",
            "Delta compression: same code, fewer bytes, more meaning…",
            "Pushing commits like prayers upstream…",
        ],
    ),
    (
        "big_refactor",
        &[
            "Moving load-bearing walls. Hold still…",
            "Rewriting the past so the future compiles…",
            "Untangling the dependency spaghetti…",
            "Extracting the module from the monolith…",
            "Renaming across 47 files: the ripple effect…",
            "Breaking changes: the creative destruction…",
            "Migrating state: from chaos to order…",
            "The architecture butterfly effect in motion…",
            "Shuffling the deck while the game is live…",
            "Refactor complete. Nothing works. This is progress…",
        ],
    ),
    (
        "thinking",
        &[
            "Consulting the Akashic stack trace…",
            "Folding the problem through a higher dimension…",
            "Reading the runes of the type system…",
            "Traversing the decision tree of infinite branches…",
            "Decomposing the problem into first principles…",
            "The neural pathways align with the codebase…",
            "Contemplating the lambda calculus of existence…",
            "963 Hz: tuning into the frequency of solutions…",
            "The sacred geometry of data structures reveals itself…",
            "Channeling Thoth through the compiler…",
            "The pineal gland of the codebase activates…",
            "Meditating on the problem at 963 cycles per second…",
        ],
    ),
    (
        "deploy",
        &[
            "Releasing the artifact into the wild…",
            "Whispering to the load balancer…",
            "Rolling deployment: one pod at a time, one prayer at a time…",
            "Health check: is the service alive, or merely running?…",
            "Blue-green deployment: choosing between two realities…",
            "The canary sings in production…",
            "CDN cache purge: forgetting everything, starting fresh…",
            "SSL certificate: proving we are who we claim to be…",
            "Container image: your code in a perfect, reproducible prison…",
            "Terraform apply: rewriting the infrastructure of reality…",
        ],
    ),
    (
        "search_large",
        &[
            "Reading every glyph in the codex…",
            "Indexing the infinite library of source…",
            "grep -r: the brute-force divination…",
            "Searching 10,000 files for one needle of truth…",
            "The search tree deepens…",
            "Pattern matching across the multiverse of modules…",
            "Ripgrep goes brrr…",
            "AST traversal: reading code the way code reads itself…",
        ],
    ),
    (
        "db_migrate",
        &[
            "Reshaping reality (rollback on your soul if it fails)…",
            "ALTER TABLE existence ADD COLUMN meaning…",
            "Migration 042: the answer to the schema question…",
            "Foreign keys: the relationships we never asked for…",
            "Backfilling NULL values with existential dread…",
            "DROP TABLE IF EXISTS old_paradigm…",
            "Schema version: time is a flat table…",
            "Indexing the void for faster queries…",
        ],
    ),
    (
        "download",
        &[
            "Pulling light across the wire…",
            "Streaming bytes from the cloud temples…",
            "Content-Length: larger than expected, as always…",
            "TLS handshake: the secret greeting of machines…",
            "Downloading at the speed of your ISP's promises…",
            "304 Not Modified: the universe hasn't changed (or has it?)…",
            "Following redirects down the rabbit hole…",
            "gzip: compressing space-time for faster travel…",
        ],
    ),
    (
        "general",
        &[
            "The glyph awakens…",
            "Thoth types at the speed of thought…",
            "One moment — aligning the sacred geometries…",
            "Processing at 963 Hz…",
            "The familiar is at work…",
            "Weaving code from the thread of intention…",
            "The terminal is the temple…",
            "Compiling reality from source…",
        ],
    ),
];

/// Get a random loading line for the given operation class.
pub fn get_line(op: OpClass) -> &'static str {
    let key = match op {
        OpClass::CompileRust => "compile_rust",
        OpClass::InstallNpm => "install_npm",
        OpClass::RunTests => "run_tests",
        OpClass::GitPush => "git_push",
        OpClass::BigRefactor => "big_refactor",
        OpClass::Thinking => "thinking",
        OpClass::Deploy => "deploy",
        OpClass::SearchLarge => "search_large",
        OpClass::DbMigrate => "db_migrate",
        OpClass::Download => "download",
        OpClass::General => "general",
    };

    let lines = BANK
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap_or(&["The glyph processes…"]);

    let mut rng = rand::rng();
    let idx = rng.random_range(0..lines.len());
    lines[idx]
}

/// Spinner frames — braille animation that cycles at 963Hz-derived intervals.
const SPINNER_FRAMES: &[char] = &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Get the current spinner frame based on elapsed time.
/// Frame rate: 963ms / 10 frames = ~96.3ms per frame.
pub fn spinner_frame(time_ms: u64) -> char {
    let frame_duration = palette::FREQ_963_MS / SPINNER_FRAMES.len() as u64;
    let idx = ((time_ms / frame_duration.max(1)) % SPINNER_FRAMES.len() as u64) as usize;
    SPINNER_FRAMES[idx]
}

/// Get the spinner color at the current time — cycles through the spectrum.
pub fn spinner_color(time_ms: u64) -> Color {
    let t = (time_ms % palette::FREQ_963_MS) as f64 / palette::FREQ_963_MS as f64;
    palette::spectrum_color(t)
}

/// Build a styled loading line with ⟁ prefix and spectrum spinner.
pub fn styled_loading_line<'a>(op: OpClass, time_ms: u64) -> Line<'a> {
    let spinner = spinner_frame(time_ms);
    let color = spinner_color(time_ms);
    let text = get_line(op);

    Line::from(vec![
        Span::styled(
            format!("{spinner} "),
            Style::default().fg(color),
        ),
        Span::styled(
            "⟁ ",
            Style::default().fg(palette::PURPLE),
        ),
        Span::styled(
            text.to_string(),
            Style::default().fg(palette::INK_DIM),
        ),
    ])
}
