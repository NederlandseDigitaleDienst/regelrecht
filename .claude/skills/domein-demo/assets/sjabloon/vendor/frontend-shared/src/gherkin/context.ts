/** What `engine.execute` returns, as far as the runner reads it. */
export interface ExecutionResult {
  outputs?: Record<string, unknown>;
  [field: string]: unknown;
}

/**
 * ExecutionContext - holds state for a single scenario execution.
 */
export class ExecutionContext {
  calculationDate: string | null = null;
  parameters: Record<string, unknown> = {};
  /**
   * The judgements an authority gives for this case (`the following
   * findings:`), keyed by open term id. Kept apart from the parameters: a
   * finding reaches every article in the execution that asks for the term,
   * a parameter only the article that is called (RFC-045 §5).
   */
  findings: Record<string, unknown> = {};
  result: ExecutionResult | null = null;
  /** Whatever the engine threw; the WASM engine throws strings as well as errors. */
  error: unknown = null;
  executed = false;
}
