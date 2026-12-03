# Questions, answers and ready

Status: draft 1. Not normative. A design for `ratchet-review`, `ratchet-session`, `ratchet-ops` and
`ratchet-github`. Built, all but `[github.draft] mirror` (section 5). The kernel needs nothing new.

This says what the plugins must be **able** to do so that a team can run a change through questions, answers and an
author's "ready" without a long tail of rounds. How a team uses it (who answers what, when a change goes to review,
how a reviewer phrases a question) is the team's process, kept in its `ratchet.toml`, prompts and charter. Every
setting below has a default that takes no side, and none requires another.

## 1. What Ratchet already does

| Plugin | Already |
| --- | --- |
| `review` | **Batches.** While any pass on a line's latest proposal is due, the author's work from findings waits, so every reviewer's answer on a head reaches the author in one round |
| `review` | **Asks once.** A decided finding is never asked again; the `findings` query carries each decision and its reason |
| `review` | **Counts misses.** A finding's `where` says whether it was on code unchanged since the line's first round |
| `flow` | **Freezes checks before work**, drafted and reviewed, and never weakened by a review |
| `session` | **Asks mid-work.** `blocked <question>` puts a question to a person before anything is pushed |
| `github` | **One brief**, edited in place, with earlier update notes minimized |

What none of it does: tie an answer to every place it applies, review again where an answer reaches, tell a question
only a person may answer from one the agent may decide, know that a change is ready, or put the person in front of the
questions with what they need to answer them.

## 2. A question names what it decides

A `finding` names one `path` and `lines`. A question about a rule is about every place the rule applies.

| Kind | Adds |
| --- | --- |
| `finding` | `sites`: a list of `{ path, lines }`, at most 64. `path` and `lines`, where given, are its first. A finding with `sites` and no `path` has none on the diff, and is only in the brief |
| `review.decision` | `rule`: at most 140 characters, what the decision makes true; and `applies_to`: name patterns, as a share's `names` are written. Neither clears anything |

| Command | Adds |
| --- | --- |
| `finding add ... --site P:L [--site P:L ...]` | Repeated, the finding's `sites` |
| `finding decide <F> fix\|defer\|wontfix [--rule T] [--applies-to P,Q]` | The rule and its reach. `--applies-to` without `--rule` is refused |

The `findings` query returns each finding's `sites`, and each decision's `rule` and `applies_to`. The brief names a
finding's other sites after its summary, and a decision's rule beside it in the Decided section. `github inline`
places a blocking finding's comment at its own path and lines, else at the first of its sites the diff shows, and
the comment names its other sites.

**Not Ratchet's:** whether reviewers must list every site before asking, and how a question is worded. That is the
reviewer's prompt.

## 3. An answer is checked where it reaches

A round is sized by the delta. A decision with a rule reaches past the delta.

- **A new cause.** A round's `cause` may be `decision`. When a line has a decision with `applies_to` recorded after its
  last round, the next review item has cause `decision`, and carries `decisions`: each decision's event, its finding,
  its rule and its patterns.
- **A new scope.** A round's `scope` may be `rule`: the delta, plus every name on the latest proposal that a pending
  decision's patterns take (`rule_names` in the item). `review done --scope rule --decisions F1,F2` records, by
  finding, which decisions the round checked. A decision is pending until a round names it, and a pending one makes a
  review due even with no new proposal. `ratchet-pipeline` gives its reviewers the decisions and the names, and
  records them.
- **The setting.** `[review] decision_scope`: `"rule"` (the default) sizes such a round as above, `"full"` makes it a
  full round, and `"delta"` leaves sizing alone and only lists the decisions in the item.
- **What it finds.** A finding the reviewer makes against a decision's rule carries `decision`, the decided finding's
  name (`finding add --decision F3a9c`), so the brief can say "breaks the rule decided in F3a9c". It is a finding like any other: whether it blocks is the
  reviewer's call and the team's config, as now.

`decision` and `rule` size effort only. The kernel still needs evidence valid for the final version on every
obligation.

**Not Ratchet's:** whether a broken rule in code the change never touched blocks.

## 4. Answers only a person gives

A `review.decision` counts from the line's voice: its author's seat, or a share under it. An agent working under the
author's share can therefore answer its own reviewer's question.

- **`[review] person_answers`**: finding categories, `[]` by default. A decision on a finding of one of them counts
  only from the seat's own key, never a share under it. `finding decide` from a share on one of them is refused, and
  says the line's person must answer.
- **In the queue.** A line with an `ask` that only a person may answer waits on `answer`, toned `person` on the board,
  and the author's agent isn't given it among its asks. Its other asks go to the agent, as now.
- **The signer.** A team that wants the person to confirm each answer lists `review.decision` in the member key's
  `confirm` ([the signer](../crates/cli/README.md#the-signer-ratchet-signer)). Nothing here requires it.

**Not Ratchet's:** which categories only a person answers. `["question"]` makes every question the person's; `[]`
leaves each to the line's voice, as now.

## 5. Ready

Ratchet doesn't know when a change is ready for review, and `ratchet-github` doesn't touch a pull request's draft
state.

| Kind | Holds | Trusted from |
| --- | --- | --- |
| `review.ready` | The proposal, the open asks it was signed over (none where `ready_requires` has `asks`), an optional `note` of at most 280 characters, and `undo` when it takes an earlier ready back | The seat whose voice the line is, by its own key: never a share. Of the marks on a line, the last in ledger order counts |

| Command | Does |
| --- | --- |
| `ready <proposal> [--note T]` | Signs `review.ready` on the line's latest proposal. Refused on an earlier one, from a share, and while anything `[review] ready_requires` names is open, each named |
| `ready <proposal> --undo [--note T]` | Signs a `review.ready` with `undo` |
| `ready --list [--json]` | The lines this seat must say ready, and what each still has open |

- **In the queue.** A line whose latest round is done, and which has no `review.ready` for its latest proposal, waits on
  `ready`, toned `person`. Its detail lists what `ready_requires` would refuse. A line waits on `ready` only where
  `[review] ready = true`; it is `false` by default, and then nothing in this section changes anything.
- **`[review] ready_requires`**: any of `asks` (an ask no decision answers), `blocking` (an open blocking finding),
  `evidence` (an obligation of the proposal without passing evidence), `review` (a review pass still due). `[]` by
  default.
- **`[review] ready_on_push`**: what a new proposal of the line does to `ready`. `"drop"` (the default): the new one
  needs its own. `"keep"`: a `ready` holds for every later proposal of the line until it is undone.
  `"keep-mechanical"`: kept when the new proposal's round is `none` or `mechanical`, else dropped.
- **`[review] ready_obligation`**: `false` by default. When `true`, each proposal of a line is bound to an obligation
  named `ready`, with `kinds = ["ready"]` and `by` the line's seat, so only that seat's `ready` evidence meets it.
  `ratchet ready` then also records that evidence. The kernel needs nothing new for this: `by` is a range of seat
  names, here of one. It closes landing until the author says ready; without it, `ready` is a signal readers act on.

**On GitHub.** A new part, `draft`, in `[github.surface] parts`:

| Command | Does |
| --- | --- |
| `github draft --pr N` | With `[review] ready = true`: a pull request whose line has no `ready` for the proposal at its head is made a draft (GraphQL `convertPullRequestToDraft`); once it has one, it is marked ready for review (`markPullRequestReadyForReview`). A pull request a person marked ready by hand while Ratchet would hold it is put back, with a marked reply saying why and what's open, at most once per head |

- `github reviewers` asks for nobody while the line waits on `ready`, and asks once it is ready.
- The brief's summary line says what the line waits on: "Waiting on the author: 2 questions open".
- `[github.draft] reply = false` stops the reply.
- `[github.draft] mirror = true` would treat the author's own "ready for review" click as asking for `ratchet ready`,
  on the author's machine, as approvals are mirrored, the signer confirming it. Not built: it needs the click's actor
  from the pull request's timeline, and an order with the `draft` part, which would put the pull request back first
  on any other machine.

**Not Ratchet's:** whether a team requires the author's ready at all, what must be settled first, what a push does
to it, and whether landing waits on it.

## 6. A session for the person

When a line waits on a person (`answer`, `ready`, `decide`), the person today reads the brief and opens their own
session to work out each answer. Ratchet already opens sessions a person can watch (`mux`), notifies on questions
(`ops notify`), and tones those items `person` on the board. It doesn't open one for the person, with what they need.

- **Attended roles.** `[session.role.<r>] attended = true`. `session` launches the role's agent through `mux` as now,
  without the runner's liveness: no prompt typed again, no nudges, no restarts, no stuck check. The session ends when
  the person closes it, and that is `done`, not a failure.
- **`ratchet answer --open <proposal> [--role R] [--wait]`**, and an **Answer** action on a review queue card that
  waits on `answer`, `ready` or `decide`, offered where a session plugin has an agent for the person's role. It opens the role's session (`[session.person] role`, `"person"` by default) in a worktree at
  the line's latest proposal, focused where the backend can focus. One per line: a second asks the backend to bring
  the first forward.
- **`{context}`.** A file in the session's directory, mode 0400, and a template value, built from the `findings` and
  `criteria` queries:
  - each open ask, with its finding, `sites`, and the code at each, and its reviewer's recommendation;
  - the checks it touches;
  - the line's decisions and rules so far;
  - what `ready_requires` still refuses;
  - the outside signals since the last round.

  JSON, with a Markdown rendering beside it (`context.md`), so a prompt can place either.
- **The person signs.** The session's agent holds no key. It drafts answers into `{output}` as
  `{ decisions: [{ finding, decision, reason, rule, applies_to }], ready: { note } | null }`. `ratchet answer --apply
  <proposal>` shows each as the command it would run; with `--sign` it runs `ratchet finding decide` for each and
  then `ratchet ready`, by the person's own key, so every refusal those commands make still holds, and the signer's
  `confirm` asks the person where it lists those kinds. `--skip F1,F2` leaves answers out.
- **Opened on its own.** `[ops.notify] open`: notice events that also open the session when first sent, any of
  `answer` and `ready` (this seat's own lines) and `round` (another's, waiting on a person). `[]` by default.

**Not Ratchet's:** the person role's prompt and agent, whether it opens on its own, and what the agent may recommend.

## 7. A quieter pull request

| Setting or behavior | Does |
| --- | --- |
| `[github.reply] top = "brief"` | A top-level reply (`github reply` with no `--to` or `--finding`) is folded into the brief, in a "From the author" block a later render keeps, not posted as a comment. With no brief yet it is posted. A reply on a thread is posted as now. `"post"` is the default |
| `[github] mention_self = false` | A marked reply writes `@login` of the pull request's own author as plain `login`, so GitHub notifies nobody: the session speaking runs as them. `true` by default |
| `[github.notes] per = "head"` | At most one update note per head: a later change on the same head edits it. `"edit"`, the default, posts one per change that matters |
| `[github.brief] where = "check"` | The brief is the summary of a check run on the head (`[github.brief] check_name`, "Ratchet brief"), concluded `neutral`, and no comment; what decides is still the `ratchet/brief` status. Check runs need a GitHub App's token. `"comment"` is the default |
| `[github.brief] link` | A URL template (`{proposal}`, `{short}`, `{pr}`) for the line's card on a board, put in the brief under its summary |

**Not Ratchet's:** which of these a team turns on.

## 8. What each team decides

- Whether a change goes to review as soon as its rounds finish, or on its author's word, and what must be settled
  first.
- How reviewers phrase questions, and whether they list every site.
- Who answers which kind of question: the author's agent, the author, or another member.
- Whether the person's session opens on its own, on request, or not at all, and what its agent does.

None of these is in a plugin's code. Each is a setting above, a prompt or a charter, and every default leaves today's
behavior as it is.

## 9. Order of work

1. **Section 5, ready,** with section 4. It touches `review` (two kinds, a queue wait, the command), `github` (the
   `draft` part, `reviewers`, the summary line) and, for `ready_obligation`, the binding hook. Its tests: a share's
   `ready` refused and ignored; `ready_requires` refusals, one per condition; each `ready_on_push`; the draft part
   against the GitHub stand-in, including a person marking ready by hand.
2. **Section 2,** sites and rules: schema, `finding add` and `decide`, the query, the brief and inline.
3. **Section 3,** the `decision` cause and the `rule` scope, on section 2.
4. **Section 6,** the attended role, `answer --open`, `{context}`, applying answers, and `[ops.notify] open`.
5. **Section 7,** each setting alone.

All five are built, with tests in `crates/cli/tests/ready.rs`, `decisions.rs`, `github_surface.rs` and
`session.rs`.

## 10. Open questions

- **Does a `ready` carry?** `ready` evidence under `ready_obligation` names the proposal it was signed on. Carried by
  its inputs, it could satisfy a later proposal that `ready_on_push = "drop"` says needs its own. Either `ratchet
  ready` records it with inputs no later proposal shares, or `drop` is enforced only by readers. The first keeps the
  kernel the authority.
- **A person's line under another's share.** Where the line's voice is a member who granted an agent working for
  someone else ([plugins](plugins.md) §14, "On behalf of"), the seat that says ready is the grantor, not the person
  who asked for the change.
- **Rules that outlive the change.** A decision's rule is scoped to its line. Some may need to hold for later changes
  too. That would be a standing obligation or a charter entry, not a review decision, and is left out here.
- **Sites from the reviewer's word.** `sites` is what the reviewer says; nothing checks that it lists every place. The
  `decision` round is the backstop, and `where = miss` counts what it finds.
