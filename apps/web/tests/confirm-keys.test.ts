import assert from 'node:assert/strict';
import { test } from 'node:test';
import { confirmDialogIsOpen, confirmKeyDisposition } from '../src/ui/confirmKeys.ts';

test('confirm dialog cancels on Escape and swallows app shortcuts', () => {
  assert.equal(confirmKeyDisposition('Escape', 'Escape', true), 'cancel');
  assert.equal(confirmKeyDisposition('Esc', 'Escape', false), 'cancel');
  assert.equal(confirmKeyDisposition('Delete', 'Delete', true), 'swallow');
  assert.equal(confirmKeyDisposition('Backspace', 'Backspace', false), 'swallow');
  assert.equal(confirmKeyDisposition('n', 'KeyN', true), 'swallow');
  assert.equal(confirmKeyDisposition('o', 'KeyO', true), 'swallow');
  assert.equal(confirmKeyDisposition('Tab', 'Tab', true), 'tab');
  assert.equal(confirmKeyDisposition('Enter', 'Enter', true), 'pass');
  assert.equal(confirmKeyDisposition(' ', 'Space', true), 'pass');
  assert.equal(confirmKeyDisposition('Enter', 'Enter', false), 'swallow');
  assert.equal(confirmDialogIsOpen(), false);
});
