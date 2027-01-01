# Contributing

**Ideas, questions and faults** go into an [issue](https://github.com/spicy-walrus/zesty-fault-proxy/issues): say what you did, what you expected, what happened, and your version (`zesty-fault-proxy --version`). Take out real hosts, logins and personal
details first. A security problem goes in private instead: [SECURITY.md](SECURITY.md).

**A change** comes as a pull request. For anything larger than a small fix, open an issue first, so that you don't build what won't be taken. It is accepted when:

- it keeps the [promises](https://github.com/spicy-walrus/zesty-fault-proxy/blob/main/AGENTS.md#five-promises), and follows [how we write Rust here](docs/rust.md),
- a new test shows what it does, and was seen to fail without it,
- what a user types or sees is changed in [the spec](docs/spec/00-overview.md) too,
- a new dependency has a reason, and the checks pass: [the commands](https://github.com/spicy-walrus/zesty-fault-proxy/blob/main/AGENTS.md#commands).

Whatever you send is under the same terms as the project, [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

## Who looks after it

One person: [@spicy-walrus](https://github.com/spicy-walrus), who alone can merge, release, publish and change the repository's settings. Nobody else gets such access without having contributed here first and been looked at for it.

The other repository of the project is [homebrew-tap](https://github.com/spicy-walrus/homebrew-tap), the Homebrew formula.
