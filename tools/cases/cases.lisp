(elle/epoch 22)
; audited: 2026-12-02
; The case runner: runs a test file in a child that prints each assertion as a case, and answers what the child wrote and how it ended.
; tools/cases/overview.md

(fn []
  (def here (path/parent (get (meta/location) :file)))
  (def child-path (path/join here "child.lisp"))
  (def helpers-path
    (path/normalize (path/join here "../../tests/lang/leek/helpers.lisp")))

  (def usage "usage: elle tools/cases/main.lisp FILE [LIMIT]\n")

  (defn run-child [path limit]
    "Run the test file at PATH in a child elle for at most LIMIT seconds: what
     it wrote as :stdout and :stderr, and its :exit, or nil where the limit
     ended it."
    (def child
      (subprocess/exec (elle/executable) [child-path path helpers-path]))
    (def out (ev/spawn (fn [] (string (port/read-all (get child :stdout))))))
    (def err (ev/spawn (fn [] (string (port/read-all (get child :stderr))))))
    (port/close (get child :stdin))
    (def code (ev/timeout limit (fn [] (subprocess/wait child))))
    (when (nil? code)
      (subprocess/kill child :sigkill)
      (subprocess/wait child))
    {:exit code :stdout (ev/join out) :stderr (ev/join err)})

  (defn judge [path limit]
    "Run the test file at PATH case by case for at most LIMIT seconds: its
     :stdout, its :stderr, and the :exit of the run."
    (def r (run-child path limit))
    (def failed?
      (any? (fn [line] (string/starts-with? line "FAIL "))
            (string/split (get r :stdout) "\n")))
    {:stdout (get r :stdout)
     :stderr (if (nil? (get r :exit))
               (string (get r :stderr) "cases: " path " ran past its limit of "
                       limit " s\n")
               (get r :stderr))
     :exit (if (and (= 0 (get r :exit)) (not failed?)) 0 1)})

  (defn run [args]
    "Run the test file ARGS names case by case, for at most the seconds ARGS
     names after it, or 60: its :stdout, :stderr and :exit."
    (def given (->array args))
    (cond
      (empty? given) {:stdout "" :stderr usage :exit 2}
      (= 1 (length given)) (judge (get given 0) 60)
      true
        (judge (get given 0) (parse-float (get given 1)))))

  {:run run})
