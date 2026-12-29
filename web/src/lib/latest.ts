/**
 * Keeps only the newest answer. A refresh that started earlier can finish later - the counts it read are older - so the
 * store asks this which result may be applied rather than letting whichever promise settles last win.
 */
export class Latest<T> {
  private n = 0;

  /** Runs `f`; resolves to its value only if no newer call has started since. */
  async run(f: () => Promise<T>): Promise<T | undefined> {
    const mine = ++this.n;
    const value = await f();
    return mine === this.n ? value : undefined;
  }
}
