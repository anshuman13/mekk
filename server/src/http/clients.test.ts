import { expect, it } from 'bun:test';
import { type Client, inFront } from './clients.js';

const client = (view: string, front?: boolean) => ({ view, front }) as Client;

it('counts a chat as looked at only while an app has it in front', () => {
  expect([...inFront([client('a', true), client('b', false)])]).toEqual(['a']);
  // Two apps have the chat open, and one of them shows it.
  expect([...inFront([client('a', false), client('a', true)])]).toEqual(['a']);
  // An app from before `front` says nothing.
  expect([...inFront([client('a')])]).toEqual(['a']);
});
