# Contributing

## Project decisions

Describe changes by the result a caller can observe. Use the
[change request form](.github/ISSUE_TEMPLATE/change.yml) to describe the
problem, expected behavior, scope and acceptance examples. Include an input
that looks similar but must produce a different answer.

Open a linked draft pull request before implementing a change. Use the
[pull request template](.github/pull_request_template.md) to explain the
contract, the options considered and the checks that distinguish them.
Keep the initial plan visible. Record later findings and changes of direction
in the discussion. Update the results with what was tested, the revision,
limitations and any remaining work.

The maintainer reviews the complete behavior, including errors, changes
to existing callers and recovery after a failed operation. A component test
alone cannot establish the behavior of the whole operation.

## Verification

Keep the implementation, its public documentation and tests for a single
behavior together. Exercise both accepted and rejected inputs. Check the
packaged crate from outside the source tree before requesting review.

## Method

This project uses the [Graphvon method](.graphvon/method.toml) and
[reference templates](.graphvon/templates/README.md). The project forms above
define the sections used on GitHub. Use the local Git checks from Graphvon
0.5.1 when preparing commits. The repository includes the method and forms.
Git hooks require installation in each checkout.
