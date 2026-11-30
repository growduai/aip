import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';

import { NAVIGATION } from './navigation';
import { ArtifactDrawerProvider } from './providers/ArtifactDrawerProvider';
import { AppRoutes } from './router';

const CASES: Array<[string, string, string]> = NAVIGATION.map((item) => [
  item.pageId,
  item.path,
  item.title,
]);

describe('页面路由', () => {
  it.each(CASES)('路径 %s 渲染对应页面', (_pageId, path, title) => {
    render(
      <MemoryRouter initialEntries={[path]}>
        <ArtifactDrawerProvider>
          <AppRoutes />
        </ArtifactDrawerProvider>
      </MemoryRouter>,
    );

    expect(screen.getByRole('heading', { level: 1, name: title })).toBeInTheDocument();
  });

  it('未知路径回落到主界面', () => {
    const home = NAVIGATION[0];

    render(
      <MemoryRouter initialEntries={['/not-a-page']}>
        <ArtifactDrawerProvider>
          <AppRoutes />
        </ArtifactDrawerProvider>
      </MemoryRouter>,
    );

    expect(screen.getByRole('heading', { level: 1, name: home.title })).toBeInTheDocument();
  });

  it('主界面不会在其它路径上误命中', () => {
    render(
      <MemoryRouter initialEntries={['/settings']}>
        <ArtifactDrawerProvider>
          <AppRoutes />
        </ArtifactDrawerProvider>
      </MemoryRouter>,
    );

    expect(screen.queryByRole('heading', { level: 1, name: NAVIGATION[0].title })).toBeNull();
  });
});
