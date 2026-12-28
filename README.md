# score-intervals

Determine exactly where events begin and end in a sequence of scores, even
when the last score covers only part of a step.

The goal is to produce the same intervals for a complete sequence and for
consecutive blocks. An invalid block should be correctable without replaying
earlier scores. Changing the space around events should only require the
original intervals.

The Rust library is under development. No package has been released.

## Contributing

See [Contributing](CONTRIBUTING.md) for the change and verification process.

## License

The library is licensed under [Apache-2.0](LICENSE). The included Graphvon
materials retain their [MIT license](.graphvon/GRAPHVON-LICENSE).
