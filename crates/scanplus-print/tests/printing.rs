//! Regression tests for scan selection, placement, copies, and render pixel sizing.

use scanplus_print::{
    LayoutError, PrintOptions, RangeMode, Scaling, Sheet, grid, layout, place, print_pixels,
    select_pages, size_points, with_copies,
};

#[test]
fn test_select_scans() {
    let options = PrintOptions::default();
    assert_eq!(select_pages(5, Some(2), &[], options), [0, 1, 2, 3, 4]);
    assert_eq!(
        select_pages(
            5,
            Some(2),
            &[],
            PrintOptions {
                range_mode: RangeMode::Current,
                ..options
            }
        ),
        [2]
    );
    assert!(
        select_pages(
            5,
            None,
            &[],
            PrintOptions {
                range_mode: RangeMode::Current,
                ..options
            }
        )
        .is_empty()
    );
    assert_eq!(
        select_pages(
            5,
            Some(0),
            &[3, 1, 9],
            PrintOptions {
                range_mode: RangeMode::Ticked,
                ..options
            }
        ),
        [1, 3]
    );
    assert_eq!(
        select_pages(
            5,
            Some(2),
            &[],
            PrintOptions {
                range_mode: RangeMode::Range,
                first: 2,
                last: 4,
                ..options
            }
        ),
        [1, 2, 3]
    );
    assert_eq!(
        select_pages(
            5,
            Some(0),
            &[],
            PrintOptions {
                range_mode: RangeMode::Range,
                first: 9,
                last: 12,
                ..options
            }
        ),
        [4]
    );
    assert_eq!(
        select_pages(
            5,
            Some(2),
            &[],
            PrintOptions {
                reverse: true,
                ..options
            }
        ),
        [4, 3, 2, 1, 0]
    );
    assert_eq!(
        select_pages(
            5,
            Some(0),
            &[3, 1, 3, usize::MAX],
            PrintOptions {
                range_mode: RangeMode::Ticked,
                ..options
            }
        ),
        [1, 3, 3]
    );
}

#[test]
fn test_real_size_and_scaling() {
    assert_eq!(size_points((600, 300), 300.0), (144.0, 72.0));
    let paper = (0.0, 0.0, 595.0, 842.0);
    let (x, y, width, height, rotation, scale) = place(
        (144.0, 72.0),
        paper,
        PrintOptions {
            auto_rotate: false,
            ..PrintOptions::default()
        },
    )
    .unwrap();
    assert_eq!((width, height, scale, rotation), (144.0, 72.0, 1.0, 0));
    assert_eq!(x, (595.0 - 144.0) / 2.0);
    assert_eq!(y, (842.0 - 72.0) / 2.0);

    let fit = place(
        (200.0, 530.0),
        paper,
        PrintOptions {
            scaling: Scaling::Fit,
            ..PrintOptions::default()
        },
    )
    .unwrap();
    assert!((fit.3 - 842.0).abs() < 1e-9);

    let shrink = place(
        (200.0, 530.0),
        paper,
        PrintOptions {
            scaling: Scaling::Shrink,
            ..PrintOptions::default()
        },
    )
    .unwrap();
    assert_eq!((shrink.2, shrink.3, shrink.5), (200.0, 530.0, 1.0));

    let fixed = place(
        (200.0, 530.0),
        paper,
        PrintOptions {
            scaling: Scaling::Zoom(0.5),
            auto_center: false,
            ..PrintOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        (fixed.0, fixed.1, fixed.2, fixed.3),
        (0.0, 0.0, 100.0, 265.0)
    );

    let landscape = place((842.0, 595.0), paper, PrintOptions::default()).unwrap();
    assert_eq!(landscape.4, 90);
    let explicit = place(
        (200.0, 530.0),
        paper,
        PrintOptions {
            rotate: 90,
            ..PrintOptions::default()
        },
    )
    .unwrap();
    assert_eq!((explicit.2, explicit.3, explicit.4), (530.0, 200.0, 90));

    assert_eq!(
        place((0.0, 12.0), paper, PrintOptions::default()),
        Err(LayoutError::ZeroPageDimension)
    );
}

#[test]
fn test_n_up_copies_and_print_pixels() {
    let paper = (0.0, 0.0, 595.0, 842.0);
    assert_eq!(grid(6, 842.0, 595.0).unwrap(), (3, 2));

    let sheets = layout(
        &[(595.0, 842.0); 6],
        &[0, 1, 2, 3, 4, 5],
        paper,
        PrintOptions {
            per_sheet: 4,
            ..PrintOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        sheets
            .iter()
            .map(|sheet| sheet.placements.len())
            .collect::<Vec<_>>(),
        [4, 2]
    );
    let collated = with_copies(
        &sheets,
        PrintOptions {
            copies: 2,
            ..PrintOptions::default()
        },
    );
    assert_eq!(
        collated
            .iter()
            .map(|sheet| sheet.placements.len())
            .collect::<Vec<_>>(),
        [4, 2, 4, 2]
    );
    let uncollated = with_copies(
        &sheets,
        PrintOptions {
            copies: 2,
            collate: false,
            ..PrintOptions::default()
        },
    );
    assert_eq!(
        uncollated
            .iter()
            .map(|sheet| sheet.placements.len())
            .collect::<Vec<_>>(),
        [4, 4, 2, 2]
    );

    let placement = layout(
        &[(144.0, 72.0)],
        &[0],
        paper,
        PrintOptions {
            auto_rotate: false,
            ..PrintOptions::default()
        },
    )
    .unwrap()[0]
        .placements[0];
    assert_eq!(print_pixels(placement, (600, 300), 600.0), (600, 300));
    assert_eq!(print_pixels(placement, (6000, 3000), 600.0), (1200, 600));
    assert_eq!(print_pixels(placement, (1000, 1000), 36.0), (72, 36));
    let ties = scanplus_print::Placement {
        rect: (0.0, 0.0, 2.5, 3.5),
        ..placement
    };
    assert_eq!(print_pixels(ties, (10, 10), 72.0), (2, 4));
}

#[test]
fn test_invalid_layout_inputs_return_errors() {
    assert_eq!(
        grid(3, 100.0, 100.0),
        Err(LayoutError::UnsupportedArrange(3))
    );
    assert_eq!(
        layout(
            &[(10.0, 10.0)],
            &[1],
            (0.0, 0.0, 100.0, 100.0),
            PrintOptions::default()
        ),
        Err(LayoutError::PageOutOfBounds {
            page: 1,
            page_count: 1
        })
    );

    let no_sheets: Vec<Sheet> = Vec::new();
    assert!(
        with_copies(
            &no_sheets,
            PrintOptions {
                copies: 0,
                ..PrintOptions::default()
            }
        )
        .is_empty()
    );
}

#[test]
fn odd_and_even_scans_go_by_their_number_in_the_list() {
    let chosen = |subset, reverse| {
        let options = PrintOptions {
            range_mode: RangeMode::Range,
            first: 2,
            last: 5,
            subset,
            reverse,
            ..PrintOptions::default()
        };
        select_pages(6, None, &[], options)
    };
    assert_eq!(chosen(scanplus_print::Subset::All, false), [1, 2, 3, 4]);
    assert_eq!(chosen(scanplus_print::Subset::Odd, false), [2, 4]);
    assert_eq!(chosen(scanplus_print::Subset::Even, true), [3, 1]);
}
