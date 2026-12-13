import { describe, expect, test } from 'bun:test';
import { isFor, parseCanvasChange, reconnectDelay } from './canvasChanges';

describe('canvas changes', () => {
    test('a change names its Project, and the Window being closed when there is one', () => {
        expect(parseCanvasChange('{"projectId":3}')).toEqual({ projectId: 3 });
        expect(parseCanvasChange('{"projectId":3,"closing":61}')).toEqual({ projectId: 3, closing: 61 });
    });

    test('a message this page does not understand is no change', () => {
        expect(parseCanvasChange('not json')).toBeNull();
        expect(parseCanvasChange('[1]')).toBeNull();
        expect(parseCanvasChange(new ArrayBuffer(2))).toBeNull();
        expect(parseCanvasChange('{"projectId":"3"}')).toEqual({});
    });

    test('a change is for the open Project, or for every Canvas when it names none', () => {
        expect(isFor({ projectId: 3 }, 3)).toBe(true);
        expect(isFor({ projectId: 4 }, 3)).toBe(false);
        expect(isFor({}, 3)).toBe(true);
        expect(isFor({ projectId: 3 }, null)).toBe(false);
    });

    test('reconnecting backs off to ten seconds', () => {
        expect(reconnectDelay(0)).toBe(500);
        expect(reconnectDelay(1)).toBe(1000);
        expect(reconnectDelay(10)).toBe(10_000);
    });
});
