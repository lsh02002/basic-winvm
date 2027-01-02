use super::{
    sprite_bpp, sprite_layout, Graphics, PutMode, ViewRect, HEIGHT, PAGE_COUNT, PALETTE, TEXT_COLS,
    TEXT_ROWS, WIDTH,
};

#[test]
fn screen_constants() {
    assert_eq!((WIDTH, HEIGHT), (320, 200));
    assert_eq!((TEXT_COLS, TEXT_ROWS), (40, 25));
    assert_eq!(PAGE_COUNT, 8);
    assert_eq!(PALETTE.len(), 16);
    assert_eq!(PALETTE[0], 0x000000);
    assert_eq!(PALETTE[15], 0xffffff);
}

#[test]
fn default_view_includes_screen_edges() {
    let view = ViewRect::default();
    assert!(view.screen);
    assert!(view.contains(0, 0));
    assert!(view.contains((WIDTH - 1) as i32, (HEIGHT - 1) as i32));
    assert!(!view.contains(-1, 0));
    assert!(!view.contains(0, -1));
    assert!(!view.contains(WIDTH as i32, 0));
    assert!(!view.contains(0, HEIGHT as i32));
}

#[test]
fn sprite_screen_modes() {
    assert_eq!(sprite_bpp(1), 2);
    assert_eq!(sprite_bpp(2), 1);
    assert_eq!(sprite_bpp(7), 4);
}

#[test]
fn sprite_layout_uses_byte_aligned_rows_and_words() {
    assert_eq!(sprite_layout(&[9, 3], 1), Ok((9, 3, 5)));
    assert_eq!(sprite_layout(&[10, 3], 2), Ok((5, 3, 5)));
    assert_eq!(sprite_layout(&[12, 3], 4), Ok((3, 3, 5)));
    assert_eq!(sprite_layout(&[4, 1], 4), Ok((1, 1, 3)));
}

#[test]
fn sprite_layout_rejects_invalid_headers() {
    assert_eq!(sprite_layout(&[], 4), Err("invalid sprite header".into()));
    assert_eq!(sprite_layout(&[4, 1], 3), Err("invalid sprite bpp".into()));
    assert_eq!(
        sprite_layout(&[0, 1], 4),
        Err("invalid sprite width".into())
    );
    assert_eq!(
        sprite_layout(&[3, 1], 4),
        Err("invalid sprite width".into())
    );
    assert_eq!(
        sprite_layout(&[4, 0], 4),
        Err("invalid sprite dimensions".into())
    );
    assert_eq!(
        sprite_layout(&[1284, 1], 4),
        Err("invalid sprite dimensions".into())
    );
    assert_eq!(
        sprite_layout(&[4, 201], 4),
        Err("invalid sprite dimensions".into())
    );
}

#[test]
fn put_operations_preserve_mode_ids_and_bit_logic() {
    let expected = [0b1100, 0b0011, 0b1000, 0b1110, 0b0110];
    for (id, &result) in expected.iter().enumerate() {
        let mode = PutMode::decode(id).unwrap();
        assert_eq!(mode.apply(0b1010, 0b1100), result);
    }

    assert!(matches!(PutMode::decode(5), Err(ref err) if err == "invalid PUT mode"));
}

// Run separately on a graphical desktop (e.g. Windows).
#[test]
#[ignore = "requires a graphical desktop"]
fn window_rendering_smoke_test() {
    let mut gfx = Graphics::new().unwrap();

    gfx.pset(2, 3, 12);
    assert_eq!(gfx.point(2, 3), 12);
    let sprite = gfx.get_sprite(2, 3, 2, 3).unwrap();
    gfx.put_sprite(6, 7, &sprite, PutMode::Pset).unwrap();
    assert_eq!(gfx.point(6, 7), 12);

    let mut style = 0xffff;
    gfx.line(10, 10, 14, 10, 5, &mut style);
    for x in 10..=14 {
        assert_eq!(gfx.point(x, 10), 5);
    }
    assert_eq!(gfx.last_point, (14, 10));

    gfx.set_view(10, 10, 20, 20, false, None, None).unwrap();
    assert_eq!(gfx.map_coord(0.0, 0.0, false, (0, 0)), Ok((10, 10)));
    gfx.pset(1, 1, 7);
    assert_eq!(gfx.point(1, 1), -1);
    gfx.reset_view();

    gfx.set_mode(1);
    gfx.pset(0, 0, 15);
    assert_eq!(gfx.point(0, 0), 3);
    assert_eq!(gfx.sprite_bits_per_pixel(), 2);
    gfx.present().unwrap();
}
