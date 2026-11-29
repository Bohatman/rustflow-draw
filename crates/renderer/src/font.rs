// Pure Rust zero-dep vector font rendering for ASCII and common unicode symbols.

#[derive(Debug, Clone)]
pub struct GlyphOutline {
    pub advance: f32,
    pub paths: Vec<Vec<(f32, f32)>>, // Series of polylines/strokes
}

pub fn get_glyph_outline(c: char) -> GlyphOutline {
    // Return vector line segments for characters 0x20..=0x7E and symbols
    match c {
        'A' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (5.0, 0.0), (10.0, 12.0)],
                vec![(2.5, 6.0), (7.5, 6.0)],
            ],
        },
        'B' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0), (7.0, 12.0), (9.0, 9.0), (7.0, 6.0), (0.0, 6.0)],
                vec![(7.0, 6.0), (9.0, 3.0), (7.0, 0.0), (0.0, 0.0)],
            ],
        },
        'C' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(10.0, 2.0), (7.0, 0.0), (3.0, 0.0), (0.0, 3.0), (0.0, 9.0), (3.0, 12.0), (7.0, 12.0), (10.0, 10.0)],
            ],
        },
        'D' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0), (6.0, 12.0), (10.0, 9.0), (10.0, 3.0), (6.0, 0.0), (0.0, 0.0)],
            ],
        },
        'E' => GlyphOutline {
            advance: 9.0,
            paths: vec![
                vec![(9.0, 0.0), (0.0, 0.0), (0.0, 12.0), (9.0, 12.0)],
                vec![(0.0, 6.0), (6.0, 6.0)],
            ],
        },
        'F' => GlyphOutline {
            advance: 9.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0), (9.0, 12.0)],
                vec![(0.0, 6.0), (6.0, 6.0)],
            ],
        },
        'G' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(10.0, 2.0), (7.0, 0.0), (3.0, 0.0), (0.0, 3.0), (0.0, 9.0), (3.0, 12.0), (7.0, 12.0), (10.0, 9.0), (10.0, 6.0), (5.0, 6.0)],
            ],
        },
        'H' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0)],
                vec![(10.0, 0.0), (10.0, 12.0)],
                vec![(0.0, 6.0), (10.0, 6.0)],
            ],
        },
        'I' => GlyphOutline {
            advance: 4.0,
            paths: vec![
                vec![(2.0, 0.0), (2.0, 12.0)],
                vec![(0.0, 0.0), (4.0, 0.0)],
                vec![(0.0, 12.0), (4.0, 12.0)],
            ],
        },
        'J' => GlyphOutline {
            advance: 8.0,
            paths: vec![
                vec![(6.0, 12.0), (6.0, 3.0), (4.0, 0.0), (1.0, 0.0), (0.0, 2.0)],
            ],
        },
        'K' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0)],
                vec![(10.0, 12.0), (0.0, 6.0), (10.0, 0.0)],
            ],
        },
        'L' => GlyphOutline {
            advance: 9.0,
            paths: vec![
                vec![(0.0, 12.0), (0.0, 0.0), (8.0, 0.0)],
            ],
        },
        'M' => GlyphOutline {
            advance: 12.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0), (6.0, 4.0), (12.0, 12.0), (12.0, 0.0)],
            ],
        },
        'N' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0), (10.0, 0.0), (10.0, 12.0)],
            ],
        },
        'O' | '0' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(3.0, 0.0), (0.0, 3.0), (0.0, 9.0), (3.0, 12.0), (7.0, 12.0), (10.0, 9.0), (10.0, 3.0), (7.0, 0.0), (3.0, 0.0)],
            ],
        },
        'P' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0), (7.0, 12.0), (10.0, 10.0), (10.0, 8.0), (7.0, 6.0), (0.0, 6.0)],
            ],
        },
        'Q' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(3.0, 0.0), (0.0, 3.0), (0.0, 9.0), (3.0, 12.0), (7.0, 12.0), (10.0, 9.0), (10.0, 3.0), (7.0, 0.0), (3.0, 0.0)],
                vec![(6.0, 4.0), (10.0, 0.0)],
            ],
        },
        'R' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 0.0), (0.0, 12.0), (7.0, 12.0), (10.0, 10.0), (10.0, 8.0), (7.0, 6.0), (0.0, 6.0)],
                vec![(5.0, 6.0), (10.0, 0.0)],
            ],
        },
        'S' | '5' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(10.0, 10.0), (7.0, 12.0), (2.0, 12.0), (0.0, 9.0), (10.0, 6.0), (0.0, 3.0), (2.0, 0.0), (7.0, 0.0), (10.0, 2.0)],
            ],
        },
        'T' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(5.0, 0.0), (5.0, 12.0)],
                vec![(0.0, 12.0), (10.0, 12.0)],
            ],
        },
        'U' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (0.0, 3.0), (3.0, 0.0), (7.0, 0.0), (10.0, 3.0), (10.0, 12.0)],
            ],
        },
        'V' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (5.0, 0.0), (10.0, 12.0)],
            ],
        },
        'W' => GlyphOutline {
            advance: 12.0,
            paths: vec![
                vec![(0.0, 12.0), (3.0, 0.0), (6.0, 6.0), (9.0, 0.0), (12.0, 12.0)],
            ],
        },
        'X' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (10.0, 0.0)],
                vec![(0.0, 0.0), (10.0, 12.0)],
            ],
        },
        'Y' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (5.0, 6.0), (10.0, 12.0)],
                vec![(5.0, 6.0), (5.0, 0.0)],
            ],
        },
        'Z' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (10.0, 12.0), (0.0, 0.0), (10.0, 0.0)],
            ],
        },
        '1' => GlyphOutline {
            advance: 8.0,
            paths: vec![
                vec![(2.0, 9.0), (5.0, 12.0), (5.0, 0.0)],
            ],
        },
        '2' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 9.0), (3.0, 12.0), (8.0, 12.0), (10.0, 9.0), (0.0, 0.0), (10.0, 0.0)],
            ],
        },
        '3' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (10.0, 12.0), (5.0, 6.0), (10.0, 6.0), (10.0, 0.0), (0.0, 0.0)],
            ],
        },
        '4' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(8.0, 0.0), (8.0, 12.0), (0.0, 4.0), (10.0, 4.0)],
            ],
        },
        '6' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(8.0, 12.0), (3.0, 9.0), (0.0, 6.0), (0.0, 2.0), (3.0, 0.0), (7.0, 0.0), (10.0, 3.0), (10.0, 5.0), (7.0, 6.0), (0.0, 6.0)],
            ],
        },
        '7' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 12.0), (10.0, 12.0), (3.0, 0.0)],
            ],
        },
        '8' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(3.0, 6.0), (0.0, 9.0), (3.0, 12.0), (7.0, 12.0), (10.0, 9.0), (7.0, 6.0), (10.0, 3.0), (7.0, 0.0), (3.0, 0.0), (0.0, 3.0), (3.0, 6.0), (7.0, 6.0)],
            ],
        },
        '9' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(0.0, 6.0), (3.0, 6.0), (10.0, 7.0), (10.0, 9.0), (7.0, 12.0), (3.0, 12.0), (0.0, 9.0), (0.0, 3.0), (3.0, 0.0), (7.0, 0.0), (10.0, 3.0)],
            ],
        },
        '.' => GlyphOutline {
            advance: 4.0,
            paths: vec![
                vec![(1.5, 0.0), (2.5, 0.0), (2.5, 1.0), (1.5, 1.0), (1.5, 0.0)],
            ],
        },
        ',' => GlyphOutline {
            advance: 4.0,
            paths: vec![
                vec![(2.0, 2.0), (2.0, 0.0), (1.0, -2.0)],
            ],
        },
        '-' => GlyphOutline {
            advance: 8.0,
            paths: vec![
                vec![(1.0, 6.0), (7.0, 6.0)],
            ],
        },
        '+' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(5.0, 2.0), (5.0, 10.0)],
                vec![(1.0, 6.0), (9.0, 6.0)],
            ],
        },
        '=' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(1.0, 4.0), (9.0, 4.0)],
                vec![(1.0, 8.0), (9.0, 8.0)],
            ],
        },
        ' ' => GlyphOutline {
            advance: 5.0,
            paths: vec![],
        },
        '•' | '✓' | '×' | '→' => GlyphOutline {
            advance: 10.0,
            paths: vec![
                vec![(3.0, 3.0), (7.0, 9.0)],
                vec![(3.0, 9.0), (7.0, 3.0)],
            ],
        },
        _ => {
            if c >= 'a' && c <= 'z' {
                let upper = c.to_ascii_uppercase();
                let mut outline = get_glyph_outline(upper);
                outline.advance *= 0.85;
                for path in &mut outline.paths {
                    for pt in path {
                        pt.0 *= 0.85;
                        pt.1 *= 0.85;
                    }
                }
                outline
            } else {
                GlyphOutline {
                    advance: 8.0,
                    paths: vec![
                        vec![(2.0, 2.0), (6.0, 2.0), (6.0, 10.0), (2.0, 10.0), (2.0, 2.0)],
                    ],
                }
            }
        }
    }
}
