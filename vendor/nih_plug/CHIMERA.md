# nih-plug, as CHIMERA ships it

nih-plug (ISC, `LICENSE`) at rev `de421011f41a6d10fc8c7a6084e4f4dee0143683`, unchanged except:

- `src/wrapper/clap/wrapper.rs`: `borrow_mut_waiting` in place of `borrow_mut` on
  `input_events`, `output_events` and `buffer_manager`, and `activate` takes `buffer_manager`
  before the `plugin` lock. FL Studio calls `activate` and `params.flush` while another thread is in
  `process`; nih-plug's `borrow_mut` panicked ("already mutably borrowed") in those `extern "C"`
  functions, which aborts the host (c0000409). Reproduced by playing notes and switching to
  Beatbox, whose latency change has nih-plug request a restart.
- `Cargo.toml`: no `[workspace]` or profiles (it is a dependency here).

Root `Cargo.toml` points the git dependency here with `[patch]`.
