pub(super) fn parse_range(args: &str) -> Result<(u32, u32), String> {
    let args = args.trim();

    if args.is_empty() || args == "-" {
        return Err("expected line number".into());
    }

    let parse = |s: &str| {
        s.trim()
            .parse::<u32>()
            .map_err(|_| "invalid line number".to_string())
    };

    let (start, end) = if let Some((a, b)) = args.split_once('-') {
        let start = if a.trim().is_empty() { 0 } else { parse(a)? };

        let end = if b.trim().is_empty() {
            u32::MAX
        } else {
            parse(b)?
        };

        (start, end)
    } else {
        let line = parse(args)?;
        (line, line)
    };

    if start > end {
        return Err("invalid line range".into());
    }

    Ok((start, end))
}

pub(super) fn parse_renum_args(args: &str) -> Result<(u32, u32, u32), String> {
    let parts: Vec<&str> = args.split(',').collect();

    if parts.len() > 3 {
        return Err("invalid RENUM arguments".into());
    }

    let parse = |index: usize, default: u32| -> Result<u32, String> {
        match parts.get(index).map(|s| s.trim()) {
            None | Some("") => Ok(default),

            Some(value) => value
                .parse::<u32>()
                .map_err(|_| "invalid RENUM number".into()),
        }
    };

    let new_start = parse(0, 10)?;
    let old_start = parse(1, 0)?;
    let step = parse(2, 10)?;

    Ok((new_start, old_start, step))
}
