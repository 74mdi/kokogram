import { describe, expect, it } from 'vitest';
import { NOT_SAVED, sendError } from './senderror';

describe('what a message that could not be queued says', () => {
  it('turns a browser storage failure into a sentence about the message', () => {
    for (const name of ['QuotaExceededError', 'InvalidStateError', 'UnknownError', 'AbortError', 'DataError', 'VersionError']) {
      expect(sendError(new DOMException(name, name))).toBe(NOT_SAVED);
      expect(sendError(new DOMException(name, name))).not.toContain(name);
    }
  });
  it('leaves every other failure with its own words', () => {
    expect(sendError(new Error('Message is empty.'))).toBe('Message is empty.');
    expect(sendError(new DOMException('NotFoundError', 'NotFoundError'))).toBe('NotFoundError');
    expect(sendError(undefined)).toBe('Could not send.');
  });
});
