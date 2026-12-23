gpui: Add `TextInputConfiguration::secure`, which tells software keyboards that
a field holds a secret such as a password. Struct literals that list every field
need `secure: false` or `..Default::default()`. The backends in this repository
ignore it for now.
