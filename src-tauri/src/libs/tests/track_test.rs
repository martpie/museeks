use crate::libs::track::{
    fold_ascii, normalize_album_artist_sort, resolve_album_artist_and_sort,
};

#[test]
fn normalize_album_artist_sort_scenarios() {
    // Strip leading "The " (case-insensitive)
    assert_eq!(normalize_album_artist_sort("The Beatles"), "Beatles");
    assert_eq!(normalize_album_artist_sort("the Kooks"), "Kooks");
    assert_eq!(normalize_album_artist_sort("The   Beatles"), "Beatles");
    assert_eq!(normalize_album_artist_sort("The The"), "The");

    // Do not strip bare "The" or empty strings
    assert_eq!(normalize_album_artist_sort("The"), "The");
    assert_eq!(normalize_album_artist_sort("The "), "The");
    assert_eq!(normalize_album_artist_sort(""), "");
    assert_eq!(normalize_album_artist_sort("   "), "");

    // Strip leading punctuation/symbols while preserving leading digits
    assert_eq!(normalize_album_artist_sort("-M-"), "M-");
    assert_eq!(normalize_album_artist_sort("...Abba"), "Abba");
    assert_eq!(normalize_album_artist_sort("50 Cent"), "50 Cent");
    assert_eq!(normalize_album_artist_sort("2Pac"), "2Pac");
    assert_eq!(normalize_album_artist_sort("3 Doors Down"), "3 Doors Down");
    assert_eq!(normalize_album_artist_sort("#1 Artist"), "1 Artist");

    // Apply both transformations in order
    assert_eq!(normalize_album_artist_sort("The -M-"), "M-");
    assert_eq!(normalize_album_artist_sort("The 1975"), "1975");

    // Preserve Unicode / multi-byte names without panicking
    assert_eq!(normalize_album_artist_sort("Édith Piaf"), "Édith Piaf");
    assert_eq!(normalize_album_artist_sort("Björk"), "Björk");
    assert_eq!(normalize_album_artist_sort("東京事変"), "東京事変");
    assert_eq!(normalize_album_artist_sort("The Édith"), "Édith");
    assert_eq!(normalize_album_artist_sort("«Édith»"), "Édith»");

    // Preserve trimmed original if no alphanumeric character remains
    assert_eq!(normalize_album_artist_sort("---"), "---");
    assert_eq!(normalize_album_artist_sort("   ---   "), "---");

    // Leave regular names unchanged
    assert_eq!(normalize_album_artist_sort("Metallica"), "Metallica");
}

#[test]
fn fold_ascii_scenarios() {
    assert_eq!(fold_ascii("Édith Piaf"), "edith piaf");
    assert_eq!(fold_ascii("Björk"), "bjork");
    assert_eq!(fold_ascii("Åkerfeldt"), "akerfeldt");
    assert_eq!(fold_ascii("Łódź"), "lodz");
    assert_eq!(fold_ascii("東京事変"), "東京事変");
}

#[test]
fn resolve_album_artist_and_sort_scenarios() {
    // Explicit ALBUMARTISTSORT is trimmed and used directly
    assert_eq!(
        resolve_album_artist_and_sort(
            Some("  The Beatles  "),
            Some("  Beatles, The  "),
            &["The Beatles".to_string()],
        ),
        ("The Beatles".to_string(), "Beatles, The".to_string())
    );

    // Whitespace-only ALBUMARTISTSORT falls back to normalized album_artist
    assert_eq!(
        resolve_album_artist_and_sort(
            Some("The Beatles"),
            Some("   "),
            &["The Beatles".to_string()],
        ),
        ("The Beatles".to_string(), "Beatles".to_string())
    );

    // Whitespace-only ALBUMARTIST falls back to first non-empty track artist
    assert_eq!(
        resolve_album_artist_and_sort(
            Some("   "),
            None,
            &["   ".to_string(), "The Kooks".to_string()],
        ),
        ("The Kooks".to_string(), "Kooks".to_string())
    );

    // Missing/empty ALBUMARTIST and artists fall back to "Unknown Artist"
    assert_eq!(
        resolve_album_artist_and_sort(Some(""), None, &["  ".to_string()]),
        ("Unknown Artist".to_string(), "Unknown Artist".to_string())
    );
}
