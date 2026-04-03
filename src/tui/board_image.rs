use std::collections::HashMap;
use std::sync::LazyLock;

use image::{DynamicImage, RgbaImage, imageops};

use super::board;

const SQUARE_SIZE: u32 = 60;
const BOARD_SIZE: u32 = SQUARE_SIZE * 8;

static SPRITES: LazyLock<HashMap<char, RgbaImage>> = LazyLock::new(|| {
    let entries: &[(char, &[u8])] = &[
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
    entries
        .iter()
        .map(|&(ch, bytes)| {
            let img = image::load_from_memory(bytes)
                .unwrap_or_else(|e| panic!("failed to load sprite for '{ch}': {e}"))
                .to_rgba8();
            (ch, img)
        })
        .collect()
});

pub fn render_board_image(fen: &str, flipped: bool, last_move_uci: Option<&str>) -> DynamicImage {
    let parsed_board = board::parse_fen_board(fen);
    let highlights = last_move_uci
        .map(board::parse_uci_squares)
        .unwrap_or_default();

    let mut img = RgbaImage::new(BOARD_SIZE, BOARD_SIZE);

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
            let [r, g, b] = board::square_rgb(board_rank, board_file, highlighted);

            let x0 = visual_file * SQUARE_SIZE;
            let y0 = visual_rank * SQUARE_SIZE;
            for dy in 0..SQUARE_SIZE {
                for dx in 0..SQUARE_SIZE {
                    img.put_pixel(x0 + dx, y0 + dy, image::Rgba([r, g, b, 255]));
                }
            }

            let piece = parsed_board[board_rank][board_file];
            if let Some(sprite) = SPRITES.get(&piece) {
                imageops::overlay(&mut img, sprite, x0 as i64, y0 as i64);
            }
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
        assert_eq!(img.width(), 480);
        assert_eq!(img.height(), 480);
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

        // a1 = board (7,0), flipped → visual (0,7); (7+0)%2 == 1 → highlight dark
        let a1_px = img.get_pixel(7 * SQUARE_SIZE, 0);
        assert_eq!([a1_px[0], a1_px[1], a1_px[2]], HIGHLIGHT_DARK_RGB);

        // a2 = board (6,0), flipped → visual (1,7); (6+0)%2 == 0 → highlight light
        let a2_px = img.get_pixel(7 * SQUARE_SIZE, SQUARE_SIZE);
        assert_eq!([a2_px[0], a2_px[1], a2_px[2]], HIGHLIGHT_LIGHT_RGB);
    }
}
