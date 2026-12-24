(elle/epoch 22)
; audited: 2026-12-24
; What tools/land asks GitHub and tells it: a pull request, the pull requests on a head, a retarget and a queue.
; tools/land/overview.md
;
; Each read is a GraphQL query with an operation name, so a stand-in client can
; answer it by name. The client runs in the checkout, where `gh` reads which
; repository {owner} and {repo} name.

(fn [gh root]
  (def pull-query
    "query Land($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      number state isCrossRepository headRefName headRefOid baseRefName mergeable
      labels(first: 20) { nodes { name } }
      autoMergeRequest { enabledAt }
      mergeQueueEntry { state }
      commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }
      timelineItems(itemTypes: [BASE_REF_CHANGED_EVENT, AUTOMATIC_BASE_CHANGE_SUCCEEDED_EVENT],
                    last: 1) {
        nodes { ... on BaseRefChangedEvent { previousRefName }
                ... on AutomaticBaseChangeSucceededEvent { oldBase } } } } } }")

  (def head-query
    "query PullsByHead($owner: String!, $name: String!, $head: String!,
                       $states: [PullRequestState!]) {
  repository(owner: $owner, name: $name) {
    pullRequests(headRefName: $head, states: $states, last: 5) {
      nodes { number state headRefName headRefOid baseRefName
              forcePushes: timelineItems(itemTypes: [HEAD_REF_FORCE_PUSHED_EVENT],
                                         last: 100) {
                nodes { ... on HeadRefForcePushedEvent {
                          beforeCommit { oid } } } } } } } }")

  (defn dig [v path]
    "The value at PATH under V, or nil where a step meets nil: a GraphQL answer
     holds null for an absent object, and get-in refuses nil."
    (fold (fn [at k] (when (not (nil? at)) (get at k))) v path))

  (defn run [words]
    "What the client answers for WORDS: its stdout, or an error naming the call."
    (let [r (subprocess/system gh words {:cwd root})]
      (unless (= (get r :exit) 0)
        (error {:error :land-error
                :message (string gh " " (string/join words " ") ": "
                                 (string/trim (get r :stderr)))}))
      (get r :stdout)))

  (defn graphql [query fields]
    (get (json/parse (run (concat ["api" "graphql" "-F" "owner={owner}" "-F"
                                   "name={repo}"] fields
                                  ["-f" (string "query=" query)])) :keys
                     :keyword) :data))

  (defn pull [n]
    "Pull request N as {:number :state :fork :head :oid :base :mergeable :labels
     :auto :queue :checks :previous-base}."
    (let [p (dig (graphql pull-query ["-F" (string "number=" n)])
                 [:repository :pullRequest])
          moved (dig p [:timelineItems :nodes])
          checks (dig p [:commits :nodes])]
      (when (nil? p)
        (error {:error :land-refusal :message (string "#" n " does not exist")}))
      {:number (get p :number)
       :state (get p :state)
       :fork (get p :isCrossRepository)
       :head (get p :headRefName)
       :oid (get p :headRefOid)
       :base (get p :baseRefName)
       :mergeable (get p :mergeable)
       :labels (map (fn [l] (get l :name)) (dig p [:labels :nodes]))
       :auto (not (nil? (get p :autoMergeRequest)))
       :queue (dig p [:mergeQueueEntry :state])
       :checks (when (not (empty? checks))
                 (dig (last checks) [:commit :statusCheckRollup :state]))
       :previous-base (when (not (empty? moved))
                        (or (get (last moved) :previousRefName)
                            (get (last moved) :oldBase)))}))

  (defn on-head [head state]
    "The pull requests whose head is HEAD in STATE (OPEN or MERGED), newest last,
     each as {:number :heads}: the last commit HEAD named for it, and the one
     before each force push that GitHub still keeps."
    (map (fn [p]
           {:number (get p :number)
            :heads (filter (fn [oid] (not (nil? oid)))
                           [(get p :headRefOid)
                            ...(map (fn [e] (dig e [:beforeCommit :oid]))
                                    (dig p [:forcePushes :nodes]))])})
         (dig (graphql head-query
                       ["-f" (string "head=" head) "-f" (string "states=" state)])
              [:repository :pullRequests :nodes])))

  (defn retarget [n]
    (run ["pr" "edit" (string n) "--base" "main"]))

  (defn queue [n]
    (run ["pr" "merge" (string n) "--auto" "--squash"]))

  {:pull pull :on-head on-head :retarget retarget :queue queue})
