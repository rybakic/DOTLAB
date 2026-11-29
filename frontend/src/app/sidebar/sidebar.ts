import { ChangeDetectionStrategy, Component } from '@angular/core';
import { RouterLink, RouterLinkActive } from '@angular/router';
import { TuiButton } from '@taiga-ui/core';

type SidebarSection = {
  title: string;
  links: readonly { route: string; icon: string; label: string }[];
};

@Component({
  selector: 'aside[appSidebar]',
  imports: [RouterLink, RouterLinkActive, TuiButton],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './sidebar.html',
  styleUrl: './sidebar.css',
})
export class Sidebar {
  protected readonly sections: readonly SidebarSection[] = [
    {
      title: 'Основные',
      links: [
        { route: '/appearance', icon: '@tui.crosshair', label: 'Прицел' },
        { route: '/window', icon: '@tui.app-window', label: 'Окно игры' },
        { route: '/binds', icon: '@tui.keyboard', label: 'Бинды' },
      ],
    },
    // { title: 'Сообщество', links: [] },
    // { title: 'Система', links: [] },
  ];
}
