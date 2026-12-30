# Contributing to PREZ

PREZ by Hadi Sarhangi Fard · https://github.com/Hadifard/prez-ai

**Found a problem?** Open an [issue](https://github.com/Hadifard/prez-ai/issues/new/choose). The most useful report is a
command whose output PREZ shortened badly: the command, what was missing, and the original (`prez show <id>`) without
private data.

**Changing the code**

```sh
git clone --depth 1 https://github.com/Hadifard/prez-ai && cd prez-ai
cargo test -p prez-core -p prez-cli
```

- `crates/prez-core`: filters and the length cap. A new filter needs a test with a real output.
- `crates/prez-cli`: the `prez` command and the hooks for each agent.
- `crates/prez-app`: the dashboard (Windows).
- Changed what gets shortened? Run the [benchmark](../docs/benchmark.md) and put the numbers in the pull request.

By sending a pull request you agree that your change is published under the [MIT license](../LICENSE).
