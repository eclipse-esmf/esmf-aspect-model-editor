/*
 * Copyright (c) 2026 Robert Bosch Manufacturing Solutions GmbH
 *
 * See the AUTHORS file(s) distributed with this work for
 * additional information regarding authorship.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * SPDX-License-Identifier: MPL-2.0
 */

import {EventEmitter, inject, Injectable} from '@angular/core';
import {ToastrService} from 'ngx-toastr';
import {take} from 'rxjs';
import {NotificationType} from '../enums';
import {NotificationModel} from '../model';

export interface NotificationOptions {
  title?: string;
  message?: string;
  link?: string;
  timeout?: number;
  hidePopup?: boolean;
  onClick?: () => void;
}

/** Display time for messages that are longer than a short confirmation, e.g. errors with a cause or messages of plugins. */
export const READABLE_NOTIFICATION_TIMEOUT = 5000;

@Injectable({providedIn: 'root'})
export class NotificationsService {
  private toastr = inject(ToastrService);

  private notifications: NotificationModel[] = [];
  private lastErrorDate: Date | null = null;
  private errorTimeout: any;
  private nbValidationErrors = 0;

  badgeText = new EventEmitter<string | null>();

  clearNotifications(notificationsToDelete?: NotificationModel[]) {
    if (!notificationsToDelete) {
      this.notifications = [];
    } else {
      this.notifications = this.notifications.filter(notification => !notificationsToDelete.includes(notification));
    }
    this.badgeText.emit(this.notifications.length === 0 ? null : `${this.notifications.length}`);
  }

  getNotifications() {
    return this.notifications;
  }

  warning({title = '', message = '', link = '', timeout = 2000, hidePopup = false}) {
    timeout = timeout !== null && timeout !== undefined ? timeout : 2000;
    const notification = new NotificationModel(title, message, link, NotificationType.Warning);
    this.notifications.unshift(notification);
    this.badgeText.emit(`${this.notifications.length}`);
    if (!hidePopup) {
      const lines = message
        .split('\n')
        .map(l => l.trim())
        .filter(Boolean);
      const hasMore = lines.length > 1 || message.length > 200;
      const toastMessage = hasMore ? `${(lines[0] || title).slice(0, 150)}... (more in notifications dialog)` : message;
      this.toastr.warning(toastMessage, title, {timeOut: timeout});
    }
  }

  error({title = '', message = '', link = '', timeout = 2000, hidePopup = false}) {
    timeout = timeout !== null && timeout !== undefined ? timeout : 2000;
    const notification = new NotificationModel(title, message, link, NotificationType.Error);
    this.notifications.unshift(notification);
    this.badgeText.emit(`${this.notifications.length}`);
    if (!hidePopup) {
      const lines = message
        .split('\n')
        .map(l => l.trim())
        .filter(Boolean);
      const hasMore = lines.length > 1 || message.length > 200;
      const toastMessage = hasMore ? `${(lines[0] || title).slice(0, 150)}... (more in notifications dialog)` : message;
      this.toastr.error(toastMessage, title, {timeOut: timeout});
    }
  }

  validationError({title = '', message = '', link = '', timeout = 2000, hidePopup = false}) {
    timeout = timeout !== null && timeout !== undefined ? timeout : 2000;
    const notification = new NotificationModel(title, message, link, NotificationType.Error);
    this.notifications.unshift(notification);
    this.badgeText.emit(`${this.notifications.length}`);
    this.nbValidationErrors++;

    const timeoutCallback = () => {
      this.errorTimeout = null;
      this.lastErrorDate = null;
      if (this.nbValidationErrors < 2 && !hidePopup) {
        this.toastr.error(message, title, {timeOut: timeout});
      } else if (!hidePopup) {
        this.toastr.error('Validation completed with errors', undefined, {timeOut: timeout});
      }
      this.nbValidationErrors = 0;
    };
    if (!this.lastErrorDate) {
      // first validation notification in the last 100ms
      this.lastErrorDate = notification.date;
      this.errorTimeout = setTimeout(timeoutCallback, 100);
    } else if (this.lastErrorDate.getTime() + 100 >= notification.date.getTime()) {
      // the next validation error is pushed under 100ms after the last
      this.lastErrorDate = notification.date;
      clearTimeout(this.errorTimeout);
      this.errorTimeout = setTimeout(timeoutCallback, 100);
    }
  }

  info({title = '', message = '', link = '', timeout = 2000, hidePopup = false, onClick}: NotificationOptions = {}) {
    timeout = timeout !== null && timeout !== undefined ? timeout : 2000;
    const notification = new NotificationModel(title, message, link, NotificationType.Info);
    this.notifications.unshift(notification);
    this.badgeText.emit(`${this.notifications.length}`);
    if (!hidePopup) {
      const toast = this.toastr.info(message, title, {timeOut: timeout});
      if (onClick) {
        toast?.onTap?.pipe(take(1)).subscribe(() => onClick());
      }
    }
  }

  success({title = '', message = '', link = '', timeout = 2000, hidePopup = false}) {
    timeout = timeout !== null && timeout !== undefined ? timeout : 2000;
    const notification = new NotificationModel(title, message, link, NotificationType.Success);
    this.notifications.unshift(notification);
    this.badgeText.emit(`${this.notifications.length}`);
    if (!hidePopup) {
      this.toastr.success(message, title, {timeOut: timeout});
    }
  }
}
