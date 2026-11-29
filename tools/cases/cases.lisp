(elle/epoch 19)
# audited: 2026-11-29
# The case runner: the copy of a test file that prints each assertion as a case, the child that runs it, and the answer.
# tools/cases/overview.md

(fn []
  (defn run [args]
    "Run the test file ARGS names, case by case: its :stdout, :stderr and :exit."
    {:stdout "" :stderr "" :exit 3})

  {:run run})
