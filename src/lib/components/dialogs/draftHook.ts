// How a settings page with a form tells the dialog around it that something typed would be lost.

/**
 * Gives the dialog's `hasDraft` the page's answer, and answers the way to take it back. A page is
 * unmounted with its tab and what its form held is gone then, so it may not be asked about: a
 * component hands the returned function to `$effect` as its teardown.
 */
export function offerDraft(model: { hasDraft: () => boolean } | undefined, open: () => boolean): () => void {
  if (model === undefined) return () => {};
  model.hasDraft = open;
  return () => {
    model.hasDraft = () => false;
  };
}
