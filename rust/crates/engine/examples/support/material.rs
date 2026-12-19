//! Forced-break edit and publication workload shared by both probes.
pub fn material(n: usize) -> String {
    (1..=n)
        .map(|p| {
            format!(
                "Page {p}. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here."
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n:::pagebreak\n\n")
}
