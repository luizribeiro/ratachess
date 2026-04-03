use std::collections::HashMap;
use std::sync::LazyLock;

use image::{DynamicImage, Rgba, RgbaImage, imageops};

use super::board;

const SQUARE_SIZE: u32 = 180;

const PIECE_CHARS: [char; 13] = [
    'K', 'Q', 'R', 'B', 'N', 'P', 'k', 'q', 'r', 'b', 'n', 'p', ' ',
];

static TILES: LazyLock<HashMap<(char, [u8; 3]), RgbaImage>> = LazyLock::new(|| {
    let sprite_entries: &[(char, &[u8])] = &[
        ('K', include_bytes!("../../assets/pieces/wK.png")),
        ('Q', include_bytes!("../../assets/pieces/wQ.png")),
        ('R', include_bytes!("../../assets/pieces/wR.png")),
        ('B', include_bytes!("../../assets/pieces/wB.png")),
        ('N', include_bytes!("../../assets/pieces/wN.png")),
        ('P', include_bytes!("../../assets/pieces/wP.png")),
        ('k', include_bytes!("../../assets/pieces/bK.png")),
        ('q', include_bytes!("../../assets/pieces/bQ.png")),
        ('r', include_bytes!("../../assets/pieces/bR.png")),
        ('b', include_bytes!("../../assets/pieces/bB.png")),
        ('n', include_bytes!("../../assets/pieces/bN.png")),
        ('p', include_bytes!("../../assets/pieces/bP.png")),
    ];
    let sprites: HashMap<char, RgbaImage> = sprite_entries
        .iter()
        .map(|&(ch, bytes)| {
            let img = image::load_from_memory(bytes)
                .unwrap_or_else(|e| panic!("failed to load sprite for '{ch}': {e}"))
                .to_rgba8();
            (ch, img)
        })
        .collect();

    let bg_colors = [
        board::LIGHT_RGB,
        board::DARK_RGB,
        board::HIGHLIGHT_LIGHT_RGB,
        board::HIGHLIGHT_DARK_RGB,
    ];

    let mut tiles = HashMap::new();
    for &bg in &bg_colors {
        for &piece in &PIECE_CHARS {
            let mut tile =
                RgbaImage::from_pixel(SQUARE_SIZE, SQUARE_SIZE, Rgba([bg[0], bg[1], bg[2], 255]));
            if let Some(sprite) = sprites.get(&piece) {
                imageops::overlay(&mut tile, sprite, 0, 0);
            }
            tiles.insert((piece, bg), tile);
        }
    }
    tiles
});

pub fn warm_cache() {
    LazyLock::force(&TILES);
}

pub fn tile_image(piece: char, bg: [u8; 3]) -> DynamicImage {
    DynamicImage::ImageRgba8(TILES[&(piece, bg)].clone())
}

#[cfg(test)]
fn render_board_image(fen: &str, flipped: bool, last_move_uci: Option<&str>) -> DynamicImage {
    let parsed_board = board::parse_fen_board(fen);
    let highlights = last_move_uci
        .map(board::parse_uci_squares)
        .unwrap_or_default();

    let board_size = SQUARE_SIZE * 8;
    let mut img = RgbaImage::new(board_size, board_size);

    for visual_rank in 0..8u32 {
        for visual_file in 0..8u32 {
            let board_rank = if flipped {
                7 - visual_rank as usize
            } else {
                visual_rank as usize
            };
            let board_file = if flipped {
                7 - visual_file as usize
            } else {
                visual_file as usize
            };

            let highlighted = highlights.contains(&(board_rank, board_file));
            let bg = board::square_rgb(board_rank, board_file, highlighted);
            let piece = parsed_board[board_rank][board_file];
            let tile = &TILES[&(piece, bg)];

            imageops::replace(
                &mut img,
                tile,
                visual_file as i64 * SQUARE_SIZE as i64,
                visual_rank as i64 * SQUARE_SIZE as i64,
            );
        }
    }

    DynamicImage::ImageRgba8(img)
}

#[cfg(test)]
mod tests {
    use super::board::{DARK_RGB, HIGHLIGHT_DARK_RGB, HIGHLIGHT_LIGHT_RGB, LIGHT_RGB};
    use super::*;

    const STARTING_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const EMPTY_FEN: &str = "8/8/8/8/8/8/8/8 w - - 0 1";

    #[test]
    fn board_image_dimensions() {
        let img = render_board_image(STARTING_FEN, false, None);
        let expected = SQUARE_SIZE * 8;
        assert_eq!(img.width(), expected);
        assert_eq!(img.height(), expected);
    }

    #[test]
    fn empty_board_square_colors() {
        let img = render_board_image(EMPTY_FEN, false, None).to_rgba8();

        let top_left = img.get_pixel(0, 0);
        assert_eq!([top_left[0], top_left[1], top_left[2]], LIGHT_RGB);

        let second_file = img.get_pixel(SQUARE_SIZE, 0);
        assert_eq!([second_file[0], second_file[1], second_file[2]], DARK_RGB);
    }

    #[test]
    fn piece_overlaid_on_square() {
        let with_piece = render_board_image("8/8/8/8/8/8/8/R7 w - - 0 1", false, None).to_rgba8();
        let without_piece = render_board_image(EMPTY_FEN, false, None).to_rgba8();

        let a1_center_x = SQUARE_SIZE / 2;
        let a1_center_y = 7 * SQUARE_SIZE + SQUARE_SIZE / 2;
        assert_ne!(
            with_piece.get_pixel(a1_center_x, a1_center_y),
            without_piece.get_pixel(a1_center_x, a1_center_y),
        );
    }

    #[test]
    fn highlighted_squares_use_highlight_colors() {
        let img = render_board_image(EMPTY_FEN, false, Some("e2e4")).to_rgba8();

        let px_e2 = img.get_pixel(4 * SQUARE_SIZE, 6 * SQUARE_SIZE);
        assert_eq!([px_e2[0], px_e2[1], px_e2[2]], HIGHLIGHT_LIGHT_RGB);

        let px_e4 = img.get_pixel(4 * SQUARE_SIZE, 4 * SQUARE_SIZE);
        assert_eq!([px_e4[0], px_e4[1], px_e4[2]], HIGHLIGHT_LIGHT_RGB);
    }

    #[test]
    fn highlighted_squares_correct_when_flipped() {
        let img = render_board_image(EMPTY_FEN, true, Some("a1a2")).to_rgba8();

        let a1_px = img.get_pixel(7 * SQUARE_SIZE, 0);
        assert_eq!([a1_px[0], a1_px[1], a1_px[2]], HIGHLIGHT_DARK_RGB);

        let a2_px = img.get_pixel(7 * SQUARE_SIZE, SQUARE_SIZE);
        assert_eq!([a2_px[0], a2_px[1], a2_px[2]], HIGHLIGHT_LIGHT_RGB);
    }

    #[test]
    fn tile_cache_has_all_combinations() {
        assert_eq!(TILES.len(), PIECE_CHARS.len() * 4);
        for tile in TILES.values() {
            assert_eq!((tile.width(), tile.height()), (SQUARE_SIZE, SQUARE_SIZE));
        }
    }
}
