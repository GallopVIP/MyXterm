---
title: Remote Desktop Gateway וכמה מסכים ב־MyXterm 1.0
slug: rd-gateway-and-several-monitors
publish: 2026-12-27
kind: announcement
summary: MyXterm 1.0 מגיע לשולחנות עבודה של Windows דרך Remote Desktop Gateway ופורס אחד מהם על כל המסכים שלכם, חינמי ובקוד פתוח.
source: 9e2e7ce718de
---

שתי יכולות שמי שעובדים על שולחנות עבודה של Windows מבקשים ראשונות נמצאות ב־[MyXterm 1.0.0](/docs/changelog#v1.0.0): RDP דרך **Remote Desktop Gateway**, ו**שולחן עבודה מרוחק אחד על כמה מסכים**. שתיהן חינמיות, כמו כל דבר ב־MyXterm.

## דרך gateway, בלי VPN

חברות רבות מאפשרות להגיע למחשב בתוך הרשת שלהן רק דרך gateway בפורט 443. ערכו את ה־session של RDP, סמנו **Through a Remote Desktop Gateway** והקלידו את הכתובת שלו. שולחן העבודה נפתח בלשונית לצד ה־sessions של SSH, ב־macOS, ב־Windows וב־Linux.

- התחברות אחת ל־gateway ולמחשב, או אחת לכל אחד. סיסמה נשלחת רק אחרי שנבדקה התעודה של המקום שאליו היא מיועדת.
- הפס שמעל שולחן העבודה מציין את הדרך, gateway › מחשב, ואומר מה ה־gateway אוסר.
- אם משהו נכשל, אתם קוראים אם זה היה ה־gateway או המחשב, ולמה.
- ייבוא מקובצי `.rdp`, Remote Desktop Connection Manager, mRemoteNG ו־Remmina ממלא את ה־gateway.

[צעד אחר צעד, כולל מה לבקש ממנהל המערכת והשגיאות הנפוצות](/articles/rd-gateway-client-mac-windows-linux).

## שולחן עבודה אחד על כל המסכים

ב־Mac או ב־PC עם Windows לחצו **Use monitors** מעל שולחן עבודה מחובר. כל מסך מקבל חלון במסך מלא. ה־Windows המרוחק רואה מסכים אמיתיים, כל אחד עם קנה מידה משלו, כך שחלון מוגדל ממלא אחד מהם ולא את כולם.

אפשר לבחור מסכים מסוימים ולהשאיר את האחרים לתוכנות שלכם. **Back to one window**, סגירה של חלון או ניתוק של מסך אף פעם לא מנתקים אתכם.

[איך משתמשים בזה, כולל קנה מידה ומגבלות](/articles/rdp-multiple-monitors-mac-windows).

## אצל מי עוד יש את שניהם

קראנו את הדפים של 16 תוכנות, ושל תוכנות קוד פתוח קטנות יותר, ב־26 בדצמבר 2026. ב־MobaXterm יש את שניהם, ב־Windows. ב־Royal TS וב־Remote Desktop Manager יש את שניהם והם לא בקוד פתוח. ב־Remmina יש את שניהם ב־Linux. MyXterm היא התוכנה החינמית בקוד פתוח היחידה שמצאנו שעושה את שני הדברים בעצמה, בחלונות שלה, גם ב־macOS וגם ב־Windows, לצד SSH, SFTP ו־VNC. [הטבלה עם מקור לכל שורה](/articles/rd-gateway-client-mac-windows-linux#compare) מראה למי יש מה. אם פספסנו תוכנה, ספרו לנו ונוסיף אותה.

## מה עדיין לא עובד

- ה־gateway חייב לקבל שם משתמש וסיסמה. Microsoft Entra ID, גורם אימות שני, כרטיס חכם ו־Kerberos לא עובדים שם; בשביל אלה השתמשו באפליקציה של Microsoft.
- ניסינו gateway אמיתי אחד, Windows Server 2022, מ־Mac. חשבונות דומיין ו־gateways אחרים לא נבדקו.
- כמה מסכים עובדים ב־macOS וב־Windows, לא ב־Linux. המחשב המרוחק חייב להיות Windows 8.1, Windows Server 2012 R2 או מאוחר יותר.

MyXterm 1.0.0 נמצא ב[דף ההורדה](/download). ה־gateway שלכם מתנהג אחרת? כתבו ב־[GitHub Discussions](https://github.com/adramelech/MyXterm/discussions) או [פתחו issue](https://github.com/adramelech/MyXterm/issues) עם הטקסט שתחת Details, בלי שמות וכתובות. אנחנו בדרך כלל מתקנים בתוך שעות עד ימים.
