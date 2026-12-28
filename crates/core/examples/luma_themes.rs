use smooth_core::config::*;
fn main() {
    let root = std::path::Path::new("themes");
    std::fs::create_dir_all(root).unwrap();
    for (name, recipe, theme, frame, layout, quality, start, end, zoom) in [
        ("Crystal", Recipe::Crystal, Theme::Auto, Frame::Dock, Proportions::BALANCED, Quality::High, "#8275ed", "#38cfda", 0.32),
        ("Pearl", Recipe::Pearl, Theme::Light, Frame::Tiles, Proportions::BALANCED, Quality::Balanced, "#9f82d4", "#ef9baf", 0.23),
        ("Prism", Recipe::Prism, Theme::Dark, Frame::Dock, Proportions::SPACIOUS, Quality::High, "#ac80ff", "#17d8eb", 0.46),
        ("Smoke", Recipe::Smoke, Theme::Dark, Frame::Classic, Proportions::COMPACT, Quality::Economy, "#506384", "#76689b", 0.16),
    ] {
        let mut c = Config::default();
        layout.apply(&mut c);
        recipe.apply(&mut c.look);
        c.look.theme = theme;
        c.bar.frame = frame;
        c.look.quality = quality;
        c.bar.zoom = zoom;
        c.look.strip_color = start.into();
        c.look.strip_end = end.into();
        if quality == Quality::Economy {
            c.bar.launch_motion = false;
            c.bar.magnify = false;
            c.look.style = MotionStyle::Calm;
        }
        let text = Appearance::export(&c).unwrap();
        let mut copy = Config::default();
        Appearance::parse(&text).unwrap().apply(&mut copy);
        assert!(recipe.matches(&copy.look));
        assert_eq!(text, Appearance::export(&copy).unwrap());
        let dest = root.join(format!("{name}.luma"));
        if dest.exists() {
            assert_eq!(std::fs::read_to_string(dest).unwrap(), text);
        } else {
            std::fs::write(dest, text).unwrap();
        }
        println!("{name}.luma verified");
    }
}
