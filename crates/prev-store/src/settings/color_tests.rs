use super::*;

#[test]
fn a_color_choice_keeps_the_picked_color() {
    let mut settings = Settings {
        accent_color: Some("#43A047".into()),
        ..Settings::default()
    };
    assert_eq!(settings.color_choice(), ColorChoice::Cove);
    for choice in [ColorChoice::Cove, ColorChoice::System, ColorChoice::Custom] {
        settings.set_color_choice(choice);
        let saved = toml::to_string(&settings).unwrap();
        let reopened: Settings = toml::from_str(&saved).unwrap();
        assert_eq!(reopened.color_choice(), choice);
        assert_eq!(reopened.accent_color, settings.accent_color);
    }
}
