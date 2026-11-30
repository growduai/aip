import type { ComponentType } from 'react';

import { ChatPage } from '../pages/chat/ChatPage';
import { EvolutionPage } from '../pages/evolution/EvolutionPage';
import { KnowledgePage } from '../pages/knowledge/KnowledgePage';
import { MainPage } from '../pages/main/MainPage';
import { MemoryPage } from '../pages/memory/MemoryPage';
import { PersonaPage } from '../pages/persona/PersonaPage';
import { SettingsPage } from '../pages/settings/SettingsPage';
import { StudioPage } from '../pages/studio/StudioPage';
import type { PageId } from './navigation';

/** 页面标识到页面组件的映射。 */
export const PAGE_COMPONENTS: Record<PageId, ComponentType> = {
  main: MainPage,
  chat: ChatPage,
  persona: PersonaPage,
  knowledge: KnowledgePage,
  memory: MemoryPage,
  studio: StudioPage,
  evolution: EvolutionPage,
  settings: SettingsPage,
};
