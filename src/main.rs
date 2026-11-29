//! qwertycard: generate printable QWERTY password cards.

mod card;
mod render;

use anyhow::{Context, bail};
use clap::{Parser, ValueEnum};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
enum Format {
    Text,
    Svg,
    Pdf,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Format::Text => "txt",
            Format::Svg => "svg",
            Format::Pdf => "pdf",
        }
    }
}

/// Generate printable QWERTY password cards.
///
/// Each card maps every key of a US keyboard to a random character, plus a
/// random code for the space bar. Treat the output like a password: print it,
/// then delete the files.
#[derive(Parser, Debug)]
#[command(version, about, long_about)]
struct Args {
    /// Number of cards to generate
    #[arg(short, long, default_value_t = 1, value_parser = clap::value_parser!(u16).range(1..=999))]
    count: u16,

    /// Output directory (created if missing)
    #[arg(short, long, default_value = "cards")]
    out_dir: PathBuf,

    /// Output format
    #[arg(short, long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Shortcut for --format pdf
    #[arg(short = 'p', long, conflicts_with = "format")]
    pdf: bool,

    /// Write the card(s) to standard output instead of files (text format only)
    #[arg(long, conflicts_with_all = ["out_dir", "pdf", "force"])]
    stdout: bool,

    /// Keys on the card
    #[arg(short, long, value_enum, default_value_t = card::Layout::Letters)]
    layout: card::Layout,

    /// Black card with white keys instead of the default white card
    /// (uses far more ink; leaves a thin white border on direct-to-card printers)
    #[arg(long)]
    dark: bool,

    /// Print the card number and date on the card
    #[arg(long)]
    label: bool,

    /// Include characters that are easy to misread on paper (l 1 I | O 0 ' " `)
    #[arg(long)]
    allow_ambiguous: bool,

    /// Overwrite existing card files
    #[arg(long)]
    force: bool,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> anyhow::Result<()> {
    let format = if args.pdf { Format::Pdf } else { args.format };

    if args.stdout && format != Format::Text {
        bail!("--stdout only works with the text format");
    }
    if format == Format::Pdf && !cfg!(feature = "pdf") {
        bail!(
            "this build has no PDF support; rebuild with `cargo build --features pdf`, or use --format svg"
        );
    }

    let chars = card::charset(args.allow_ambiguous);
    let date = today_utc();
    let label = args.label.then_some(date.as_str());
    let mut rng = rand::rngs::OsRng;
    let theme = if args.dark {
        render::Theme::dark()
    } else {
        render::Theme::light()
    };

    if args.stdout {
        for i in 1..=args.count as usize {
            let c = card::generate(&mut rng, &chars, args.layout);
            print!("{}", render::text(&c, i, label));
            if i < args.count as usize {
                println!();
            }
        }
        return Ok(());
    }

    fs::create_dir_all(&args.out_dir)
        .with_context(|| format!("creating {}", args.out_dir.display()))?;

    // Check every target first so a clash doesn't leave a half-written batch.
    let paths: Vec<PathBuf> = (1..=args.count as usize)
        .map(|i| {
            args.out_dir
                .join(format!("card_{i:03}.{}", format.extension()))
        })
        .collect();
    if !args.force {
        if let Some(existing) = paths.iter().find(|p| p.exists()) {
            bail!(
                "{} already exists; use --force to overwrite, or pick another --out-dir",
                existing.display()
            );
        }
    }

    for (i, path) in paths.iter().enumerate() {
        let c = card::generate(&mut rng, &chars, args.layout);
        let index = i + 1;
        let bytes = match format {
            Format::Text => render::text(&c, index, label).into_bytes(),
            Format::Svg => render::svg(&c, index, label, &theme).into_bytes(),
            Format::Pdf => render_pdf(&c, index, label, &theme)?,
        };
        write_private(path, &bytes, args.force)?;
    }

    println!(
        "Generated {} card(s) in '{}'. Print them, then delete the files.",
        args.count,
        args.out_dir.display()
    );
    Ok(())
}

#[cfg(feature = "pdf")]
fn render_pdf(
    c: &card::Card,
    index: usize,
    date: Option<&str>,
    theme: &render::Theme,
) -> anyhow::Result<Vec<u8>> {
    render::pdf(c, index, date, theme)
}

#[cfg(not(feature = "pdf"))]
fn render_pdf(
    _: &card::Card,
    _: usize,
    _: Option<&str>,
    _: &render::Theme,
) -> anyhow::Result<Vec<u8>> {
    unreachable!("PDF support is checked before generating")
}

/// Write a file readable only by the owner (on Unix). Refuses to overwrite
/// unless `force` is set.
fn write_private(path: &Path, bytes: &[u8], force: bool) -> anyhow::Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true);
    if force {
        opts.create(true).truncate(true);
    } else {
        opts.create_new(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(path)
        .with_context(|| format!("creating {}", path.display()))?;
    f.write_all(bytes)
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

/// Today's date (UTC) as YYYY-MM-DD, without a date library.
fn today_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(20_786), (2026, 11, 29));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn cli_is_valid() {
        use clap::CommandFactory;
        Args::command().debug_assert();
    }

    #[test]
    fn write_private_refuses_overwrite_without_force() {
        let dir = std::env::temp_dir().join(format!("qwertycard-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("card.txt");
        let _ = fs::remove_file(&p);
        write_private(&p, b"one", false).unwrap();
        assert!(write_private(&p, b"two", false).is_err());
        write_private(&p, b"three", true).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"three");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&p).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
