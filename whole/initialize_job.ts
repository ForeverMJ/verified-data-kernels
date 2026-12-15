import {lstatSync, mkdirSync, readdirSync, writeFileSync} from "node:fs"
import {join} from "node:path"

export function initializeJob(directory: string, goal: unknown) {
  try {
    mkdirSync(directory)
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error
    if (!lstatSync(directory).isDirectory() || readdirSync(directory).length !== 0) {
      throw new Error("Boulder job output must be a new or empty directory: "+directory)
    }
  }
  // Concurrent launchers may both observe an empty directory. Only the
  // creator of goal.yaml owns the run and can dispatch workers.
  writeFileSync(join(directory, "goal.yaml"), JSON.stringify(goal, null, 2)+"\n", {flag: "wx"})
}
