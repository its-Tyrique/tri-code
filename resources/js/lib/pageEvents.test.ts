import { describe, expect, test } from 'bun:test';
import { isFor, parsePageEvent, reconnectDelay } from './pageEvents';

describe('page events', () => {
    test('a Canvas change names its Project, and the Window being closed when there is one', () => {
        expect(parsePageEvent('{"type":"canvasChanged","projectId":3}')).toEqual({
            type: 'canvasChanged',
            projectId: 3,
        });
        expect(parsePageEvent('{"type":"canvasChanged","projectId":3,"closing":61}')).toEqual({
            type: 'canvasChanged',
            projectId: 3,
            closing: 61,
        });
    });

    test('a notice names the agent window it came from', () => {
        expect(
            parsePageEvent('{"type":"notice","projectId":3,"windowId":61,"from":"claude","message":"done"}'),
        ).toEqual({ type: 'notice', projectId: 3, windowId: 61, from: 'claude', message: 'done' });
    });

    test('a quit with unsaved files asks the page', () => {
        expect(parsePageEvent('{"type":"quitRequested"}')).toEqual({ type: 'quitRequested' });
    });

    test('a shown Window names its Project', () => {
        expect(parsePageEvent('{"type":"windowShown","projectId":3,"windowId":61}')).toEqual({
            type: 'windowShown',
            projectId: 3,
            windowId: 61,
        });
        expect(parsePageEvent('{"type":"windowShown","projectId":3}')).toBeNull();
    });

    test('a message this page does not understand is no event', () => {
        expect(parsePageEvent('not json')).toBeNull();
        expect(parsePageEvent('[1]')).toBeNull();
        expect(parsePageEvent(new ArrayBuffer(2))).toBeNull();
        expect(parsePageEvent('{"projectId":3}')).toBeNull();
        expect(parsePageEvent('{"type":"notice","projectId":3,"windowId":61,"from":"claude"}')).toBeNull();
    });

    test('a Canvas change is for the open Project, or for every Canvas when it names none', () => {
        expect(isFor({ type: 'canvasChanged', projectId: 3 }, 3)).toBe(true);
        expect(isFor({ type: 'canvasChanged', projectId: 4 }, 3)).toBe(false);
        expect(isFor({ type: 'canvasChanged' }, 3)).toBe(true);
        expect(isFor({ type: 'canvasChanged', projectId: 3 }, null)).toBe(false);
    });

    test('reconnecting backs off to ten seconds', () => {
        expect(reconnectDelay(0)).toBe(500);
        expect(reconnectDelay(1)).toBe(1000);
        expect(reconnectDelay(10)).toBe(10_000);
    });
});
