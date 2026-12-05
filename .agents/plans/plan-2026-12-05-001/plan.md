# Implementation Plan: `Report` Messages in `Chart::apply()`

See also: [implementation_plan.md](file:///C:/Users/lovas/.gemini/antigravity-cli/brain/9c795b56-a827-42b4-919d-aea9fd146de4/implementation_plan.md)

1. **`Action::Move { to }`**: Notify `action.0` (and afloat ships with LOS/ally vision to `to`).
2. **`Action::Moor { island }`**: Keep notifying `action.0` (and optionally ships with LOS/ally vision).
3. **`Action::AskClue`**: Keep notifying only `action.0` (Clues are private).
4. **`Action::Bombard { target }`**:
   - Notify `action.0` (attacker) with hit/miss, remaining hull, and whether `target` sank.
   - Notify `target` (victim) and all afloat onlookers with LOS/ally vision to `target`'s cell with who fired (`action.0`) and whether `target` sank.
5. **`Action::ProposeAlliance { to }`**: Notify `action.0` and `to`.
6. **`Action::AcceptAlliance { proposer }`**: Notify all ships (Exception #1).
7. **`Action::BreakAlliance`**: Notify all ships (Exception #1).
8. **`Action::Declare`**: Notify all ships with the named cell (Exception #2).
9. **`Action::Hold`**: No `Report` needed.
